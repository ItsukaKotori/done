use crate::error::{ApiError, AppResult};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub enum InstanceRole {
    Primary(InstanceGuard),
    Secondary,
}

type ShowHandler = Arc<dyn Fn() + Send + Sync>;

pub struct InstanceGuard {
    _file: File,
    socket_path: PathBuf,
    stop: Arc<AtomicBool>,
    handler: Arc<Mutex<Option<ShowHandler>>>,
}

impl InstanceGuard {
    pub fn set_show_handler(&self, cb: ShowHandler) {
        *self.handler.lock().unwrap() = Some(cb);
    }
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // 唤醒阻塞在 accept 的线程
        let _ = UnixStream::connect(&self.socket_path);
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

fn try_flock(file: &File) -> std::io::Result<()> {
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

pub fn acquire(data_dir: &Path) -> AppResult<InstanceRole> {
    std::fs::create_dir_all(data_dir).map_err(ApiError::internal)?;
    let lock_path = data_dir.join("instance.lock");
    let socket_path = data_dir.join("instance.sock");
    let file = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(ApiError::internal)?;

    if let Err(e) = try_flock(&file) {
        let raw = e.raw_os_error().unwrap_or(0);
        if raw == libc::EWOULDBLOCK || raw == libc::EAGAIN {
            signal_primary(&socket_path);
            return Ok(InstanceRole::Secondary);
        }
        return Err(ApiError::internal(e));
    }

    // Primary：清理陈旧 socket 并绑定
    let _ = std::fs::remove_file(&socket_path);
    let listener = UnixListener::bind(&socket_path).map_err(ApiError::internal)?;
    let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));

    let stop = Arc::new(AtomicBool::new(false));
    let handler: Arc<Mutex<Option<ShowHandler>>> = Arc::new(Mutex::new(None));
    let thread_stop = stop.clone();
    let thread_handler = handler.clone();
    thread::spawn(move || {
        loop {
            let (stream, _) = match listener.accept() {
                Ok(pair) => pair,
                Err(_) => {
                    if thread_stop.load(Ordering::SeqCst) {
                        break;
                    }
                    continue;
                }
            };
            if thread_stop.load(Ordering::SeqCst) {
                break;
            }
            let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
            let mut line = String::new();
            let mut reader = BufReader::new(&stream);
            let _ = reader.read_line(&mut line);
            if line.trim() == "show-main" {
                let cb = thread_handler.lock().unwrap().clone();
                if let Some(cb) = cb {
                    cb();
                }
            }
            if thread_stop.load(Ordering::SeqCst) {
                break;
            }
        }
    });

    Ok(InstanceRole::Primary(InstanceGuard {
        _file: file,
        socket_path,
        stop,
        handler,
    }))
}

fn signal_primary(socket_path: &Path) {
    for attempt in 0..10 {
        match UnixStream::connect(socket_path) {
            Ok(mut stream) => {
                let _ = stream.write_all(b"show-main\n");
                let _ = stream.flush();
                return;
            }
            Err(_) => {
                if attempt < 9 {
                    thread::sleep(Duration::from_millis(20));
                }
            }
        }
    }
}
