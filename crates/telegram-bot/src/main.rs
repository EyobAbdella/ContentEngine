use dotenvy::dotenv;
mod repost;
mod channel_manager;
mod reel_downloader;

#[tokio::main]
async fn main() {
    dotenv().ok();
    tokio::join!(
        repost::run(),
        channel_manager::run(),
    );

}




