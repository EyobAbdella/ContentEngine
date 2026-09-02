use anyhow::{Context, Result};
use std::process::Command;

pub fn extract_audio(video_path: &str, output_audio_path: &str) -> Result<()> {
    // whisper.cpp needs 16kHz, mono, 16-bit PCM WAV
    let status = Command::new("ffmpeg")
        .args([
            "-y", // Overwrite output files
            "-i", video_path,
            "-ar", "16000",
            "-ac", "1",
            "-c:a", "pcm_s16le",
            output_audio_path,
        ])
        .status()
        .context("Failed to execute ffmpeg for audio extraction")?;

    if !status.success() {
        anyhow::bail!("ffmpeg failed to extract audio with status {}", status);
    }
    
    Ok(())
}

pub fn extract_frames(video_path: &str, output_dir: &str) -> Result<()> {
    // 1 frame every 5 seconds
    let output_pattern = format!("{}/frame_%04d.jpg", output_dir);
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-i", video_path,
            "-vf", "fps=1/5,scale=-1:480",
            "-q:v", "10",
            &output_pattern,
        ])
        .status()
        .context("Failed to execute ffmpeg for frame extraction")?;

    if !status.success() {
        anyhow::bail!("ffmpeg failed to extract frames with status {}", status);
    }

    Ok(())
}
