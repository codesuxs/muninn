use muninn_event_processing::Worker;
#[tokio::main]
async fn main() -> std::io::Result<()> {
    let url = std::env::var("MUNINN_WORKER_URL")
        .map_err(|_| std::io::Error::other("worker configuration missing"))?;
    let worker = Worker::connect(&url)
        .await
        .map_err(|_| std::io::Error::other("worker database unavailable"))?;
    worker.run().await;
    Ok(())
}
