use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use done_lib::commands::update::{
    cancel_update_download_with, check_for_updates_with, download_update_with,
    get_update_status_with, is_release_url_allowed, release_url_for, reveal_target_for,
    set_auto_check_updates_with, should_reveal, stale_release_url,
};
use done_lib::update::service::{UpdateOptions, UpdatePhase, UpdateService, UpdateStatus};
use done_lib::update::transport::{BoxFuture, CancelToken, DownloadError, UpdateTransport};

#[derive(Default)]
struct FakeTransport {
    json: Mutex<VecDeque<Value>>,
    text: Mutex<VecDeque<String>>,
    downloads: Mutex<VecDeque<Vec<u8>>>,
}

impl UpdateTransport for FakeTransport {
    fn fetch_json<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, Result<Value, String>> {
        let next = self.json.lock().unwrap().pop_front();
        Box::pin(async move { next.ok_or_else(|| "no release".to_string()) })
    }

    fn fetch_text<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, Result<Option<String>, String>> {
        let next = self.text.lock().unwrap().pop_front();
        Box::pin(async move { Ok(next) })
    }

    fn download<'a>(
        &'a self,
        _url: &'a str,
        part: &'a Path,
        _cancel: CancelToken,
        _progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync + 'a>,
    ) -> BoxFuture<'a, Result<(), DownloadError>> {
        let bytes = self
            .downloads
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_default();
        Box::pin(async move {
            std::fs::write(part, bytes).map_err(|_| DownloadError::new("write failed"))
        })
    }
}

fn release_payload(tag: &str) -> Value {
    json!({
        "tag_name": tag,
        "name": tag,
        "draft": false,
        "prerelease": false,
        "html_url": format!("https://github.com/ItsukaKotori/done/releases/tag/{tag}"),
        "published_at": "2026-12-17T00:00:00.000Z",
        "assets": [
            {"name": "Done-mac-arm64.dmg", "browser_download_url": "https://github.com/ItsukaKotori/done/releases/download/x/Done-mac-arm64.dmg"},
            {"name": "Done-mac-arm64.dmg.sha256", "browser_download_url": "https://github.com/ItsukaKotori/done/releases/download/x/Done-mac-arm64.dmg.sha256"}
        ]
    })
}

fn new_service(
    dir: &Path,
    json: Vec<Value>,
    text: Vec<String>,
    downloads: Vec<Vec<u8>>,
) -> UpdateService {
    let transport = Arc::new(FakeTransport {
        json: Mutex::new(json.into()),
        text: Mutex::new(text.into()),
        downloads: Mutex::new(downloads.into()),
    });
    UpdateService::new(UpdateOptions {
        current_version: "0.2.0".to_string(),
        state_path: dir.join("update-state.json"),
        downloads_dir: dir.join("downloads"),
        repo: ("ItsukaKotori".to_string(), "done".to_string()),
        packaged: true,
        now: Arc::new(|| 1_700_000_000_000),
        transport,
    })
}

fn checksum(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[tokio::test]
async fn update_status_round_trips() {
    let dir = tempfile::TempDir::new().unwrap();
    let service = new_service(dir.path(), vec![release_payload("v0.3.0")], vec![], vec![]);
    let status = get_update_status_with(&service);
    assert_eq!(status.phase, UpdatePhase::Idle);

    let status = check_for_updates_with(&service).await;
    assert_eq!(status.phase, UpdatePhase::Available);
    assert_eq!(status.latest.unwrap().tag, "v0.3.0");

    let status = set_auto_check_updates_with(&service, false);
    assert!(!status.auto_check);
    let reloaded = new_service(dir.path(), vec![], vec![], vec![]);
    assert!(!reloaded.get_status().auto_check);
    let cancelled = cancel_update_download_with(&service);
    assert_eq!(cancelled.phase, UpdatePhase::Available);
}

#[tokio::test]
async fn show_downloaded_update_requires_a_verified_file() {
    let dir = tempfile::TempDir::new().unwrap();
    let failed = new_service(
        dir.path(),
        vec![release_payload("v0.3.0")],
        vec![checksum(b"other")],
        vec![b"bytes".to_vec()],
    );
    check_for_updates_with(&failed).await;
    let status = download_update_with(&failed).await;
    assert_eq!(status.error.as_deref(), Some("更新文件校验失败"));
    assert!(reveal_target_for(&failed).is_none());

    let bytes = b"verified".to_vec();
    let ok = new_service(
        dir.path(),
        vec![release_payload("v0.3.0")],
        vec![checksum(&bytes)],
        vec![bytes.clone()],
    );
    check_for_updates_with(&ok).await;
    let status = download_update_with(&ok).await;
    assert_eq!(status.phase, UpdatePhase::Downloaded);
    let target = reveal_target_for(&ok).unwrap();
    assert_eq!(std::fs::read(target).unwrap(), bytes);
}

#[test]
fn open_release_rejects_non_github_url() {
    assert!(is_release_url_allowed(
        "https://github.com/ItsukaKotori/done/releases/tag/v0.3.0"
    ));
    assert!(is_release_url_allowed(
        "https://github.com/ItsukaKotori/done/releases"
    ));
    assert!(!is_release_url_allowed(
        "https://example.com/ItsukaKotori/done/releases"
    ));
    assert!(!is_release_url_allowed(
        "http://github.com/ItsukaKotori/done/releases"
    ));
    assert!(!is_release_url_allowed(
        "https://github.com/ItsukaKotori/done/../../attacker/repo"
    ));
    assert!(!is_release_url_allowed(
        "https://github.com/ItsukaKotori/ItsukaComic/releases"
    ));

    let dir = tempfile::TempDir::new().unwrap();
    let service = new_service(dir.path(), vec![], vec![], vec![]);
    assert_eq!(
        release_url_for(&service),
        "https://github.com/ItsukaKotori/done/releases"
    );
}

#[tokio::test]
async fn release_url_prefers_latest_release_page() {
    let dir = tempfile::TempDir::new().unwrap();
    let service = new_service(dir.path(), vec![release_payload("v0.3.0")], vec![], vec![]);
    check_for_updates_with(&service).await;
    assert_eq!(
        release_url_for(&service),
        "https://github.com/ItsukaKotori/done/releases/tag/v0.3.0"
    );
}

#[test]
fn reveals_only_a_newly_verified_download() {
    let base = UpdateStatus {
        phase: UpdatePhase::Available,
        current_version: "0.2.0".to_string(),
        auto_check: true,
        latest: None,
        download: None,
        downloaded: None,
        error: None,
    };
    let mut downloaded = base.clone();
    downloaded.phase = UpdatePhase::Downloaded;
    assert!(should_reveal(&base, &downloaded));
    assert!(!should_reveal(&downloaded, &downloaded));
}

#[test]
fn exposes_the_release_url_only_for_stale_assets() {
    let dir = tempfile::TempDir::new().unwrap();
    let service = new_service(dir.path(), vec![], vec![], vec![]);
    let mut status = UpdateStatus {
        phase: UpdatePhase::Available,
        current_version: "0.2.0".to_string(),
        auto_check: true,
        latest: None,
        download: None,
        downloaded: None,
        error: Some("更新文件已失效，请重新检查更新".to_string()),
    };
    assert_eq!(
        stale_release_url(&service, &status).as_deref(),
        Some("https://github.com/ItsukaKotori/done/releases")
    );
    status.error = Some("更新文件下载失败".to_string());
    assert!(stale_release_url(&service, &status).is_none());
}
