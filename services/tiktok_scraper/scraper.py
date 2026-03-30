import logging
from curl_cffi.requests import AsyncSession
from config import SCRAPER_TIMEOUT_MS
from parser import extract_from_urlebird
from models import ScrapedVideo
from typing import List

logger = logging.getLogger(__name__)

async def scrape_tiktok_hashtag(niche: str) -> List[ScrapedVideo]:
    url = f"https://urlebird.com/hash/{niche}/"
    
    try:
        logger.info(f"Fetching TikTok niche via Urlebird: #{niche}")
        
        timeout_sec = SCRAPER_TIMEOUT_MS / 1000.0 if SCRAPER_TIMEOUT_MS else 30.0
        
        async with AsyncSession(impersonate="chrome110") as client:
            logger.debug("Fetching page...")
            response = await client.get(
                url,
                timeout=timeout_sec
            )
            response.raise_for_status()
            logger.debug("Done fetching page!")
            
            videos = extract_from_urlebird(response.text)
            
            if not videos:
                logger.warning(f"Extraction failed for #{niche} on Urlebird")

            return videos
            
    except Exception as e:
        logger.error(f"Failed to fetch {url}: {e}")
        return []
