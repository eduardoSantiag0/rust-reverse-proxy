use redes_proxy::pool::ThreadPool;
use std::{sync::mpsc, time::Duration};

#[test]
fn workers_run_concurrently_and_queue_is_bounded() {
    let pool = ThreadPool::new(2, 1);
    let (ready_tx, ready_rx) = mpsc::channel();
    let mut release = Vec::new();
    for _ in 0..2 {
        let ready = ready_tx.clone();
        let (tx, rx) = mpsc::channel();
        release.push(tx);
        assert!(pool.try_execute(Box::new(move || {
            ready.send(()).unwrap();
            let _ = rx.recv_timeout(Duration::from_secs(4));
        })).is_ok());
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    let (done_tx, done_rx) = mpsc::channel();
    assert!(pool.try_execute(Box::new(move || { done_tx.send(()).unwrap(); })).is_ok());
    let rejected = pool.try_execute(Box::new(|| {})).is_err();
    for tx in release { let _ = tx.send(()); }
    assert!(rejected);
    done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
}
