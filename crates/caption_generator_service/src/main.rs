use anyhow::Result;
use std::env;
use caption_generator_service::generate_caption;

#[tokio::main]
async fn main() -> Result<()> {
    // We expect 2 arguments: the video file path and the whisper model file path
    let args: Vec<String> = env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: caption_generator_service <video_path> <whisper_model_path>");
        std::process::exit(1);
    }

    let video_path = &args[1];
    let model_path = &args[2];

    let caption = generate_caption(video_path, model_path).await?;

    println!("\n=================================");
    println!("✨ GENERATED CAPTION ✨");
    println!("=================================\n");
    println!("{}", caption);
    println!("\n=================================");

    Ok(())
}
