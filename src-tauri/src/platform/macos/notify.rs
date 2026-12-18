use crate::domain::types::{FocusTodo, ShowMainPayload};
use crate::error::{ApiError, AppResult};
use crate::platform::macos::windows::WindowManager;
use crate::services::scheduler::{Notifier, NotifyItem};
use block2::RcBlock;
use core::ptr::NonNull;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, ProtocolObject};
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_foundation::{NSBundle, NSDictionary, NSError, NSObject, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification,
    UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse,
    UNNotificationSettings, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

pub const NOTIFY_UNSUPPORTED_MSG: &str =
    "系统通知不可用，请到系统设置 → 通知 中开启 Done. 的通知权限";

#[derive(Debug, Clone)]
pub struct NotificationPlan {
    pub title: String,
    pub body: String,
    pub focus: NotifyItem,
    pub with_sound: bool,
}

/// 规格 §7.8：单条按任务标题/时间；多条按实际过期数汇总并截断 120 字符。
pub fn plan_notifications(
    items: &[NotifyItem],
    with_sound: bool,
) -> Option<NotificationPlan> {
    let first = items.first()?.clone();
    let (title, body) = if items.len() == 1 {
        let it = &items[0];
        let title = format!(
            "{}{}",
            if it.overdue { "⚠ 已过期 · " } else { "" },
            it.title
        );
        let body = it
            .time_of_day
            .as_deref()
            .filter(|t| !t.is_empty())
            .map(|t| format!("提醒时间 {t}"))
            .unwrap_or_else(|| "定时提醒".to_string());
        (title, body)
    } else {
        let late = items.iter().filter(|i| i.overdue).count();
        let title = if late > 0 {
            format!("⚠ {late} 条任务已过期")
        } else {
            format!("{} 条提醒", items.len())
        };
        let joined = items
            .iter()
            .map(|i| i.title.as_str())
            .collect::<Vec<_>>()
            .join("、");
        let body: String = joined.chars().take(120).collect();
        (title, body)
    };
    Some(NotificationPlan {
        title,
        body,
        focus: first,
        with_sound,
    })
}

struct DelegateIvars {
    handler: Arc<dyn Fn(i64, String) + Send + Sync>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[ivars = DelegateIvars]
    struct NotifyDelegate;

    unsafe impl NSObjectProtocol for NotifyDelegate {}

    unsafe impl UNUserNotificationCenterDelegate for NotifyDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            completion_handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            completion_handler.call((
                UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,
            ));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion_handler: &block2::DynBlock<dyn Fn()>,
        ) {
            if let Some((todo_id, date)) = extract_focus(response) {
                let handler = self.ivars().handler.clone();
                // 回调线程不确定；切到后台线程让 Tauri 窗口调用走事件循环派发。
                std::thread::spawn(move || handler(todo_id, date));
            }
            completion_handler.call(());
        }
    }
);

impl NotifyDelegate {
    fn new(handler: Arc<dyn Fn(i64, String) + Send + Sync>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(DelegateIvars { handler });
        unsafe { msg_send![super(this), init] }
    }
}

fn extract_focus(response: &UNNotificationResponse) -> Option<(i64, String)> {
    let notification = response.notification();
    let request = notification.request();
    let content = request.content();
    let user_info = content.userInfo();
    let dict: &NSDictionary<NSString, NSObject> =
        unsafe { user_info.cast_unchecked::<NSString, NSObject>() };
    let todo_key = NSString::from_str("todoId");
    let date_key = NSString::from_str("occurrenceDate");
    let todo_obj = dict.objectForKey(&todo_key)?;
    let todo_str = todo_obj.downcast::<NSString>().ok()?;
    let todo_id: i64 = todo_str.to_string().parse().ok()?;
    let date_obj = dict.objectForKey(&date_key)?;
    let date_str = date_obj.downcast::<NSString>().ok()?;
    Some((todo_id, date_str.to_string()))
}

fn bundle_available() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}

pub struct MacNotifier {
    // 非 bundle 环境（tauri dev 直接运行 target/debug 下的裸可执行文件）没有
    // UNUserNotificationCenter 单例，访问它会抛 NSException 终止进程；此时保留 None。
    center: Option<Retained<UNUserNotificationCenter>>,
    #[allow(dead_code)]
    delegate: Option<Retained<NotifyDelegate>>,
    auth_requested: AtomicBool,
    seq: AtomicU64,
}

// UNUserNotificationCenter 是线程安全的系统单例；delegate 内部仅持有 Arc 回调。
unsafe impl Send for MacNotifier {}
unsafe impl Sync for MacNotifier {}

impl MacNotifier {
    pub fn new(_app: AppHandle, wm: Arc<WindowManager>) -> Arc<Self> {
        let (center, delegate) = if bundle_available() {
            let center = UNUserNotificationCenter::currentNotificationCenter();
            let handler: Arc<dyn Fn(i64, String) + Send + Sync> =
                Arc::new(move |todo_id, date| {
                    wm.show_main(Some(ShowMainPayload {
                        focus_todo: Some(FocusTodo { todo_id, date }),
                        ..Default::default()
                    }));
                });
            let delegate = NotifyDelegate::new(handler);
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            (Some(center), Some(delegate))
        } else {
            (None, None)
        };
        Arc::new(Self {
            center,
            delegate,
            auth_requested: AtomicBool::new(false),
            seq: AtomicU64::new(0),
        })
    }

    pub fn request_authorization(&self) {
        if self.auth_requested.swap(true, Ordering::SeqCst) {
            return;
        }
        let Some(center) = &self.center else {
            log::warn!("通知不可用：当前运行环境缺少应用 bundle");
            return;
        };
        let options = UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
        let block = RcBlock::new(|_granted: Bool, _err: *mut NSError| {});
        center.requestAuthorizationWithOptions_completionHandler(options, &block);
    }

    async fn authorization_status(&self) -> Option<UNAuthorizationStatus> {
        let center = self.center.as_ref()?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = Arc::new(Mutex::new(Some(tx)));
        {
            let block = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
                let status = unsafe { settings.as_ref().authorizationStatus() };
                if let Some(tx) = tx.lock().unwrap().take() {
                    let _ = tx.send(status);
                }
            });
            center.getNotificationSettingsWithCompletionHandler(&block);
        }
        match tokio::time::timeout(Duration::from_secs(2), rx).await {
            Ok(Ok(status)) => Some(status),
            _ => None,
        }
    }

    async fn request_authorization_now(&self) -> bool {
        let Some(center) = &self.center else {
            return false;
        };
        let (tx, rx) = tokio::sync::oneshot::channel();
        let tx = Arc::new(Mutex::new(Some(tx)));
        {
            let block = RcBlock::new(move |granted: Bool, _err: *mut NSError| {
                if let Some(tx) = tx.lock().unwrap().take() {
                    let _ = tx.send(granted.as_bool());
                }
            });
            center.requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
                &block,
            );
        }
        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(granted)) => granted,
            _ => false,
        }
    }

    pub async fn is_supported(&self) -> bool {
        if !bundle_available() {
            return false;
        }
        match self.authorization_status().await {
            Some(status) if status == UNAuthorizationStatus::Denied => false,
            Some(status) if status == UNAuthorizationStatus::NotDetermined => {
                self.auth_requested.store(true, Ordering::SeqCst);
                let granted = self.request_authorization_now().await;
                granted
                    && matches!(
                        self.authorization_status().await,
                        Some(
                            UNAuthorizationStatus::Authorized
                                | UNAuthorizationStatus::Provisional
                                | UNAuthorizationStatus::Ephemeral
                        )
                    )
            }
            Some(status) => {
                status == UNAuthorizationStatus::Authorized
                    || status == UNAuthorizationStatus::Provisional
                    || status == UNAuthorizationStatus::Ephemeral
            }
            None => false,
        }
    }

    fn deliver(
        &self,
        title: &str,
        body: &str,
        with_sound: bool,
        todo_id: i64,
        occurrence_date: &str,
    ) {
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        if with_sound {
            content.setSound(Some(&UNNotificationSound::defaultSound()));
        }
        let todo_key = NSString::from_str("todoId");
        let date_key = NSString::from_str("occurrenceDate");
        let todo_val = NSString::from_str(&todo_id.to_string());
        let date_val = NSString::from_str(occurrence_date);
        let keys: [&NSString; 2] = [&todo_key, &date_key];
        let objects: [&NSString; 2] = [&todo_val, &date_val];
        let dict = NSDictionary::from_slices(&keys, &objects);
        let any_dict: &NSDictionary =
            unsafe { (&*dict).cast_unchecked::<AnyObject, AnyObject>() };
        unsafe {
            content.setUserInfo(any_dict);
        }
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let id = NSString::from_str(&format!("done-{millis}-{seq}"));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &id, &content, None,
        );
        let block = RcBlock::new(|_err: *mut NSError| {});
        if let Some(center) = &self.center {
            center.addNotificationRequest_withCompletionHandler(&request, Some(&block));
        } else {
            log::warn!("通知不可用：当前运行环境缺少应用 bundle");
        }
    }

    pub fn send_test(&self) -> AppResult<()> {
        if !bundle_available() || self.center.is_none() {
            return Err(ApiError::new(
                "NOTIFY_UNSUPPORTED",
                NOTIFY_UNSUPPORTED_MSG,
            ));
        }
        self.deliver("Done.", "这是一条测试通知", true, 0, "");
        Ok(())
    }
}

impl Notifier for MacNotifier {
    fn notify(&self, items: &[NotifyItem], with_sound: bool) {
        let Some(plan) = plan_notifications(items, with_sound) else {
            return;
        };
        if self.center.is_none() {
            log::warn!("通知不可用：当前运行环境缺少应用 bundle");
            return;
        }
        self.deliver(
            &plan.title,
            &plan.body,
            plan.with_sound,
            plan.focus.todo_id,
            &plan.focus.occurrence_date,
        );
    }
}
