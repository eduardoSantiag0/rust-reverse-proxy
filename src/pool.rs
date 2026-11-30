/// Um trabalho é executável uma única vez.
pub type Job = Box<dyn FnOnce() + Send + 'static>;

pub struct ThreadPool {
    // TODO Passo 4: campos para fila limitada e workers.
}
impl ThreadPool {
    pub fn new(_workers: usize, _queue_capacity: usize) -> Self { todo!("Passo 4: criar workers") }
    /// Não deve bloquear esperando espaço na fila; devolva o job se estiver cheia.
    pub fn try_execute(&self, _job: Job) -> Result<(), Job> { todo!("Passo 4: distribuir trabalho") }
}
// TODO: finalize os workers e libere recursos ao destruir o pool.
