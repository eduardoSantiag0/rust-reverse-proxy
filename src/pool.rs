use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};

/// Um trabalho é executável uma única vez.
pub type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct ThreadPool {
    sender: Option<mpsc::SyncSender<Job>>,
    workers: Vec<JoinHandle<()>>,
}

impl ThreadPool {
    pub fn new(workers: usize, queue_capacity: usize) -> Self {
        assert!(workers > 0, "o pool precisa de pelo menos um worker");
        let (sender, receiver) = mpsc::sync_channel::<Job>(queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let workers = (0..workers)
            .map(|_| {
                let receiver = Arc::clone(&receiver);
                thread::spawn(move || loop {
                    let job = receiver.lock().expect("fila envenenada").recv();
                    match job {
                        Ok(job) => {
                            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                        }
                        Err(_) => break,
                    }
                })
            })
            .collect();
        Self {
            sender: Some(sender),
            workers,
        }
    }

    pub fn try_execute(&self, job: Job) -> Result<(), Job> {
        self.sender
            .as_ref()
            .expect("pool ativo")
            .try_send(job)
            .map_err(|err| match err {
                mpsc::TrySendError::Full(job) | mpsc::TrySendError::Disconnected(job) => job,
            })
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        drop(self.sender.take());
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}
