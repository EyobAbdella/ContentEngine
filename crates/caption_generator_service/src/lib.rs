pub mod ffmpeg_utils;
pub mod whisper_runner;

use ai_engine::AiRequest;
use anyhow::{Context, Result};
use std::fs;
use walkdir::WalkDir;

pub async fn generate_caption(video_path: &str, model_path: &str) -> Result<String> {
    println!("Starting caption generation for: {}", video_path);
    
    // Create temporary directory for extraction uniquely for this run
    let uuid = uuid::Uuid::new_v4().to_string();
    let temp_dir = format!("/tmp/caption_generator_{}", uuid);
    fs::create_dir_all(&temp_dir)?;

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
    let system_prompt = "You are an expert storyteller and content creator for social media platforms like TikTok, YouTube Shorts, and Instagram Reels. You craft standalone, compelling story captions that hook readers with fascinating trivia and facts. You NEVER reference the video, clip, or footage itself — you write as if you're telling a story directly to the reader.";

    let user_prompt = format!(
    "Generate a captivating, storytelling caption for a social media post based on the provided transcription and images.

    Strict Rules for the style:
    - First, identify the core subject, person, movie, game, or topic shown in the visuals.
    - Expand on this topic using your own deep knowledge! Add fascinating external context, trivia, or behind-the-scenes facts about the subject.
    - Start with a powerful 'hook' paragraph (e.g., a surprising fact, a 'Did you know...?' question, or a bold statement).
    - Follow with ONE short, detailed paragraph providing the fascinating context, history, or explanation you came up with.
    - Write exactly 2 SHORT paragraphs. The entire text MUST be under 75 words total. Be extremely concise.

    CRITICAL — NEVER do any of the following:
    - NEVER say 'this clip', 'this video', 'this scene', 'this footage', 'in this clip', 'the clip features', 'the clip shows'.
    - NEVER reference the source material as a clip, video, or show being watched (e.g., do NOT write 'This clip features Bryan Cranston from Breaking Bad').
    - NEVER describe what is happening on screen. Instead, tell a standalone story or share a fact ABOUT the subject.
    - Do NOT include labels like 'Caption:'.

    - Tone should be informative, engaging, and enthusiastic.
    - You may include 2-3 relevant hashtags at the very end.
    
    Transcription:
    {}

    Now generate the story caption.",
    transcription
    );

    let ai_req = AiRequest::new(system_prompt, &user_prompt);
    
    let caption = ai_req.gemini_multimodal(&frame_paths).await.context("Failed to call Gemini multimodal")?;

    // Cleanup
    println!("Cleaning up temporary files...");
    let _ = fs::remove_dir_all(temp_dir);

    Ok(caption)
}
