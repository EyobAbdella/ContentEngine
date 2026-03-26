pub mod ffmpeg_utils;
pub mod whisper_runner;

use ai_engine::AiRequest;
use anyhow::{Context, Result};
use std::env;
use std::fs;
use walkdir::WalkDir;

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

    println!("Starting caption generation for: {}", video_path);
    
    // Create temporary directory for extraction
    let temp_dir = "/tmp/caption_generator";
    fs::create_dir_all(temp_dir)?;

    let audio_path = format!("{}/audio.wav", temp_dir);
    let frames_dir = format!("{}/frames", temp_dir);
    fs::create_dir_all(&frames_dir)?;

    // 1. Extract audio
    println!("Extracting audio...");
    ffmpeg_utils::extract_audio(video_path, &audio_path)?;

    // 2. Extract frames
    println!("Extracting frames...");
    ffmpeg_utils::extract_frames(video_path, &frames_dir)?;

    // 3. Transcribe audio with local whisper
    println!("Transcribing audio...");
    let transcription = whisper_runner::transcribe_audio(model_path, &audio_path)?;
    println!("Transcription complete. Length: {} chars", transcription.len());
    
    println!("\n--- Transcribed Text ---");
    println!("{}", transcription);
    println!("------------------------\n");

    // 4. Collect frames
    let mut frame_paths = Vec::new();
    for entry in WalkDir::new(&frames_dir).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.extension().map_or(false, |ext| ext == "jpg") {
            frame_paths.push(path.to_string_lossy().into_owned());
        }
    }
    frame_paths.sort();
    
    // Ensure we don't send too many frames, Gemini might hit payload limits
    // Limiting to ~10-20 frames is generally safe.
    let max_frames = 15;
    if frame_paths.len() > max_frames {
        println!("Too many frames({}), sampling {} frames...", frame_paths.len(), max_frames);
        let step = frame_paths.len() / max_frames;
        frame_paths = frame_paths.into_iter().step_by(step).take(max_frames).collect();
    }
    
    if frame_paths.is_empty() {
        eprintln!("Warning: No frames were extracted.");
    }

    // 5. Query Gemini
    println!("Sending data to Gemini...");
    // let system_prompt = "You are an expert social media manager and content creator. Your task is to generate a highly engaging, catchy, and relevant caption for a video based on its visual frames and the spoken dialogue (transcription).";
    
    // let user_prompt = format!(
    //     "Here is the transcription of the video: \n\"{}\"\n\nI have attached frames extracted from the video every 5 seconds. Please provide an engaging caption for social media (with relevant emojis and hashtags) that perfectly matches the context of the speech and visual actions.",
    //     transcription
    // );





    let system_prompt = "You are a top-tier social media expert, viral content strategist, and short-form video caption writer. You create highly engaging, attention-grabbing captions optimized for platforms like TikTok, Instagram Reels, and YouTube Shorts. You MUST strictly follow the output format. Do not explain anything. Do not add extra text.";

    let user_prompt = format!(
    "Generate exactly ONE short, catchy, viral caption for a short-form video.

    Strict Rules:
    - Output ONLY one line
    - Format: <caption text> <space> <hashtag1> <space> <hashtag2>
    - Maximum 2 hashtags only
    - Do NOT include more than 1 emoji
    - No extra text, no explanations, no quotes
    - Do NOT include labels like 'Caption:' or anything else
    - Keep it short, punchy, and engaging
    - Use natural, trending style (hooks, emotion, curiosity)
    - You may include emojis if they improve engagement
    - Base the caption on BOTH the visuals (frames) and the transcription
    - If you do not follow the format exactly, your answer is invalid

    Transcription:
    {}

    Now generate the caption.",
    transcription
    );





    let ai_req = AiRequest::new(system_prompt, &user_prompt);
    
    let caption = ai_req.gemini_multimodal(&frame_paths).await.context("Failed to call Gemini multimodal")?;

    println!("\n=================================");
    println!("✨ GENERATED CAPTION ✨");
    println!("=================================\n");
    println!("{}", caption);
    println!("\n=================================");

    // Cleanup
    println!("Cleaning up temporary files...");
    let _ = fs::remove_dir_all(temp_dir);

    Ok(())
}
