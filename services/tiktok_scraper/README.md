# TikTok Scraper

A lightweight Python microservice built with **FastAPI** and **Scrapling** to scrape TikTok video metadata based on niches (hashtags or keywords).

This service acts as an HTTP API layer that bypasses TikTok's anti-bot protections using Scrapling's `StealthyFetcher`. It extracts real-time engagement data directly from TikTok's internal JSON (`__UNIVERSAL_DATA_FOR_REHYDRATION__`), making it highly robust and fully decoupled from the main Rust pipeline.

## Features

- 🕵️‍♀️ **Anti-Bot Evasion**: Automatically handles Canvas noise, WebRTC blocks, CDP leak patching, and more.
- ⚡ **JSON Extraction**: Direct parsing of embedded backend data rather than flimsy DOM scraping.
- 🚀 **FastAPI Powered**: Synchronous-feeling asynchronous endpoints ready for high-concurrency requests.
- ⚙️ **Optimized Payload**: Stops loading images, fonts, and media entirely to speed up stealth page loads by ~25%.

## Prerequisites

- Python 3.10+
- The `venv` configured with requirements

## Installation

The dependencies and virtual environment use standard Python tooling:

```bash
cd services/tiktok_scraper
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```
*(Note: Initial installation includes `patchright` via `scrapling`, which downloads custom Chromium binaries and may take a while on slower connections.)*

## Usage

Simply boot the API server using the provided executable script:

```bash
./run.sh
```

By default, the server runs on port `8100` (configurable via `SCRAPER_PORT`). The first time you run it, Scrapling will silently download any required headless browser drivers.

## API Endpoints

### 1. Scrape Niche
**`GET /scrape`**

Scrapes TikTok for videos related to a specified niche/hashtag.

*Parameters:*
- `niche` (required): The keyword or hashtag to search (e.g., `gym`, `fitness`).
- `max_results` (optional): Limit the number of returned videos (default: `30`).

*Example Request:*
```bash
curl "http://localhost:8100/scrape?niche=gym&max_results=5"
```

*Example Response:*
```json
{
  "videos": [
    {
      "video_id": "73194832...",
      "author_username": "fitness_guy",
      "author_nickname": "Fitness Guy 💪",
      "description": "Insane deadlift PR! #gym #motivation",
      "create_time": 1709423180,
      "view_count": 154000,
      "like_count": 21000,
      "comment_count": 540,
      "share_count": 120,
      "play_count": 154000,
      "video_url": "https://www.tiktok.com/@fitness_guy/video/73194832...",
      "duration_secs": 15,
      "hashtags": ["gym", "motivation"]
    }
  ]
}
```

### 2. Health Check
**`GET /health`**

*Example Request:*
```bash
curl "http://localhost:8100/health"
```

## Interactive API Documentation (Swagger)

Since this microservice is built with FastAPI, it automatically generates interactive API documentation. You can access it directly in your browser:

- **Swagger UI:** `http://localhost:8100/docs` 
- **ReDoc:** `http://localhost:8100/redoc`

You can use the Swagger UI to visually test the `/scrape` endpoint directly from your browser without needing to run `curl` commands.

## Configuration

You can configure the service using Environment Variables or directly in `config.py`:

| Variable | Default | Description |
|----------|---------|-------------|
| `SCRAPER_PORT` | `8100` | The port the FastAPI server listens on. |
| `SCRAPER_TIMEOUT_MS` | `30000` | Max milliseconds to wait for a TikTok page load. |
| `HEADLESS` | `True` | Whether to hide the GUI. Recommended `True`. |
| `PROXY` | `None` | (Optional) Format: `http://user:pass@host:port` |
| `DISABLE_RESOURCES` | `[images, media, font...]` | Asset types to block for faster stealth loading. |

## Integration with Rust (`tiktok_sniffer`)

This service is designed specifically to feed raw, filtered video data into the Rust `tiktok_sniffer`. The typical loop is:
1. Rust polls `tiktok_scraper` on an interval.
2. `tiktok_scraper` leverages Python's massive web scraping ecosystem (`scrapling`) to get undetected JSON data.
3. Rust scores the returned engagement stats and handles downloading + cross-posting high-performing viral content.
