use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::{
    collections::HashMap,
    io,
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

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

struct IdleConnection {
    stream: TcpStream,
    since: Instant,
}

#[derive(Clone)]
pub(crate) struct ConnectionPool {
    idle: Arc<Mutex<HashMap<SocketAddr, Vec<IdleConnection>>>>,
    capacity: usize,
    timeout: Duration,
}

impl ConnectionPool {
    pub(crate) fn new(capacity: usize, timeout: Duration) -> io::Result<Self> {
        if timeout.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "tempo ocioso inválido",
            ));
        }
        let pool = Self {
            idle: Arc::new(Mutex::new(HashMap::new())),
            capacity,
            timeout,
        };
        let idle = Arc::downgrade(&pool.idle);
        let sweep_interval = timeout.min(Duration::from_secs(1));
        thread::Builder::new()
            .name("upstream-idle".into())
            .spawn(move || loop {
                thread::sleep(sweep_interval);
                let Some(idle) = idle.upgrade() else { break };
                idle.lock()
                    .expect("pool envenenado")
                    .retain(|_, connections| {
                        connections.retain(|connection| connection.since.elapsed() < timeout);
                        !connections.is_empty()
                    });
            })?;
        Ok(pool)
    }

    pub(crate) fn take(&self, upstream: SocketAddr) -> Option<TcpStream> {
        loop {
            let connection = self
                .idle
                .lock()
                .expect("pool envenenado")
                .get_mut(&upstream)?
                .pop()?;
            if connection.since.elapsed() < self.timeout && is_idle(&connection.stream) {
                return Some(connection.stream);
            }
        }
    }

    pub(crate) fn put(&self, upstream: SocketAddr, stream: TcpStream) {
        let mut idle = self.idle.lock().expect("pool envenenado");
        let connections = idle.entry(upstream).or_default();
        connections.retain(|connection| connection.since.elapsed() < self.timeout);
        if connections.len() < self.capacity {
            connections.push(IdleConnection {
                stream,
                since: Instant::now(),
            });
        }
    }
}

fn is_idle(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return false;
    }
    // EOF, dados pendentes e erros invalidam a conexão ociosa.
    let mut byte = [0u8; 1];
    let empty = stream
        .peek(&mut byte)
        .is_err_and(|err| err.kind() == io::ErrorKind::WouldBlock);
    empty && stream.set_nonblocking(false).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Read,
        net::{Shutdown, TcpListener},
    };

    fn pair() -> (TcpStream, TcpStream, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stream = TcpStream::connect(address).unwrap();
        let (peer, _) = listener.accept().unwrap();
        peer.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        (stream, peer, address)
    }

    #[test]
    fn idle_stream_is_reused_but_closed_peer_is_discarded() {
        let pool = ConnectionPool::new(1, Duration::from_secs(5)).unwrap();
        let (stream, peer, address) = pair();
        let local = stream.local_addr().unwrap();
        pool.put(address, stream);
        let stream = pool.take(address).unwrap();
        assert_eq!(stream.local_addr().unwrap(), local);
        peer.shutdown(Shutdown::Write).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        assert_eq!(stream.peek(&mut [0u8; 1]).unwrap(), 0);
        pool.put(address, stream);
        assert!(pool.take(address).is_none());
    }

    #[test]
    fn idle_stream_is_closed_on_expiration_without_checkout() {
        let pool = ConnectionPool::new(1, Duration::from_millis(20)).unwrap();
        let (stream, mut peer, address) = pair();
        pool.put(address, stream);
        assert_eq!(peer.read(&mut [0u8; 1]).unwrap(), 0);
        assert!(pool.take(address).is_none());
    }
}
