use emulator::Emulator;
use anyhow::Result;
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() -> Result<()> {



    let mut emulator = Emulator::new(
            "192.168.8.121:3669",
           "http://localhost:4723",
           "com.instagram.android",
           ".activity.MainTabActivity"
    );

    emulator.create_session().await?;
    sleep(Duration::from_secs(5)).await;
    emulator.tap_on_screen(500, 820).await?;
    sleep(Duration::from_secs(10)).await;
    emulator.wait_until_text_disappears("AndroidWifi").await?;
    emulator.tap_on_screen(84, 158).await?;
    emulator.close_session().await?;
    emulator.terminate_app("com.android.settings").await?;
    Ok(())
}



