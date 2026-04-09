from fastapi import FastAPI, Query
from scraper import scrape_tiktok_hashtag
import uvicorn
import logging
from config import SCRAPER_PORT

logging.basicConfig(level=logging.INFO)

app = FastAPI(title="TikTok Sniffer Scraper API")

@app.get("/scrape")
async def scrape_niche(
    niche: str = Query(..., description="Hashtag or keyword, e.g. 'gym'"),
    max_results: int = Query(30, description="Max videos to return"),
):
    videos = await scrape_tiktok_hashtag(niche)
    return {"videos": videos[:max_results]}

@app.get("/health")
async def health():
    return {"status": "ok"}

if __name__ == "__main__":
    uvicorn.run(app, host="0.0.0.0", port=SCRAPER_PORT)
