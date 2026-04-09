use anyhow::{Context, Result};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

pub fn transcribe_audio(model_path: &str, audio_path: &str) -> Result<String> {
    // Load model
    let ctx_params = WhisperContextParameters::default();
    let ctx = WhisperContext::new_with_params(model_path, ctx_params)
        .context("Failed to load Whisper model")?;

    let mut state = ctx.create_state().context("Failed to create Whisper state")?;

    // Read the WAV file. We'll use a simple byte array reading.
    // However, whisper-rs requires f32 samples scaled to [-1.0, 1.0].
    // Since we exported 16-bit PCM, we must read pairs of bytes, convert to i16, then to f32.
    let bytes = std::fs::read(audio_path).context("Failed to read audio file")?;
    
    // Simplistic WAV parsing - assuming 44 byte header (typical for PCM WAV)
    if bytes.len() < 44 {
        anyhow::bail!("Audio file too small to be a valid WAV");
    }

    let audio_data = &bytes[44..];
    let mut samples = Vec::with_capacity(audio_data.len() / 2);
    
    for chunk in audio_data.chunks_exact(2) {
        let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
        samples.push(sample as f32 / 32768.0);
    }

    // Set up parameters
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_print_progress(false);
    params.set_print_special(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);

    // Run Whisper
    state.full(params, &samples)
        .context("Failed to run whisper transcription")?;

    let num_segments = state.full_n_segments().context("Failed to get segments")?;
    let mut transcription = String::new();

    for i in 0..num_segments {
        if let Ok(segment) = state.full_get_segment_text(i) {
            transcription.push_str(&segment);
            transcription.push(' ');
        }
    }

    Ok(transcription.trim().to_string())
}
