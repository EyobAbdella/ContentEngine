use dotenvy::dotenv;
use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use std::env;
use std::sync::Arc;

mod member_scraper;
mod user_adder;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();

    let api_id: i32 = env::var("TELEGRAM_API_ID")
        .expect("TELEGRAM_API_ID not set")
        .parse()?;
    
    let session = Arc::new(SqliteSession::open("telegram_session.db").await?);
    
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let client = Client::new(handle);
    let runner = pool.runner;
    
    let _network_handle = tokio::spawn(async move {
        runner.run().await;
        Ok::<(), std::io::Error>(())
    });

    if !client.is_authorized().await? {
        println!("Error: The session is not authorized. Please log in first.");
        return Ok(());
    }

    // member_scraper::run_scraper(&client).await?;

    user_adder::run_adder(&client).await?;
    drop(client);
    
    Ok(())
}
