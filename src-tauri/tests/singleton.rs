use done_lib::singleton::{acquire, InstanceRole};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[test]
fn second_instance_signals_primary_show_main() {
    let dir = tempfile::tempdir().unwrap();
    let primary = match acquire(dir.path()).unwrap() {
        InstanceRole::Primary(g) => g,
        InstanceRole::Secondary => panic!("first must be primary"),
    };
    let (tx, rx) = mpsc::channel::<()>();
    let tx = Arc::new(Mutex::new(tx));
    primary.set_show_handler(Arc::new(move || {
        let _ = tx.lock().unwrap().send(());
    }));
    assert!(matches!(acquire(dir.path()).unwrap(), InstanceRole::Secondary));
    rx.recv_timeout(Duration::from_secs(2)).expect("show-main signal");
}

#[test]
fn handler_can_be_replaced_and_socket_cleaned_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("instance.sock");
    let primary = match acquire(dir.path()).unwrap() {
        InstanceRole::Primary(g) => g,
        InstanceRole::Secondary => panic!("first must be primary"),
    };
    assert!(socket.exists());
    let (tx1, rx1) = mpsc::channel::<()>();
    let tx1 = Arc::new(Mutex::new(tx1));
    primary.set_show_handler(Arc::new(move || {
        let _ = tx1.lock().unwrap().send(());
    }));
    assert!(matches!(acquire(dir.path()).unwrap(), InstanceRole::Secondary));
    rx1.recv_timeout(Duration::from_secs(2)).expect("first handler signal");

    let (tx, rx) = mpsc::channel::<()>();
    let tx = Arc::new(Mutex::new(tx));
    primary.set_show_handler(Arc::new(move || {
        let _ = tx.lock().unwrap().send(());
    }));
    assert!(matches!(acquire(dir.path()).unwrap(), InstanceRole::Secondary));
    rx.recv_timeout(Duration::from_secs(2)).expect("replaced handler signal");
    drop(primary);
    assert!(!socket.exists());
    // 释放后可以重新成为 Primary
    let _reacquired = match acquire(dir.path()).unwrap() {
        InstanceRole::Primary(g) => g,
        InstanceRole::Secondary => panic!("should be primary after drop"),
    };
}
