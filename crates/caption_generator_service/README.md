# Caption Generator Service

This service processes video files to generate social media captions. It extracts audio using FFmpeg, transcribes it locally using Whisper, samples frames from the video, and sends the multimodal data to Gemini to produce a viral-ready caption.

## Prerequisites

### Local Whisper.cpp (libclang)
The `whisper-rs` crate requires `libclang-dev` to build correctly on Linux.

```bash
sudo apt install libclang-dev
```

### Download Whisper Model
You need a whisper-compatible `.bin` model file. You can download one from HuggingFace:

```bash
# Download a whisper binary model (tiny or base works perfectly)
wget "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin"
```

## Running the Service

You can run the service by providing the path to a video file and the path to your downloaded whisper model.

```bash
# Run it!
cargo run -p caption_generator_service -- ./my_test_video.mp4 ./ggml-base.en.bin
```

## Configuration
Ensure `GEMEINI_API_KEY` is set in your `.env` file at the root of the project.
