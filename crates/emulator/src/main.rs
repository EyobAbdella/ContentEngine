use emulator::Emulator;
use anyhow::Result;
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() -> Result<()> {
    let mut emulator = Emulator::new(
        "192.168.8.105:5555",
        "http://localhost:4723"
    );

    emulator.create_session().await?;
    sleep(Duration::from_secs(5)).await;
    emulator.tap_on_screen(64, 135).await?;
    emulator.close_session().await?;

    Ok(())

}


