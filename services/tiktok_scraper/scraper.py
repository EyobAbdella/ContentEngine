import logging
import asyncio
from typing import List
from models import ScrapedVideo
from parser import extract_from_urlebird
from scrapling.fetchers import AsyncStealthySession

logger = logging.getLogger(__name__)

async def scrape_tiktok_hashtag(niche: str) -> List[ScrapedVideo]:
    url = f"https://urlebird.com/hash/{niche}/"
    
    try:
        logger.info(f"Fetching Urlebird for: {niche}")
        
        async with AsyncStealthySession(headless=True) as session:
            logger.debug("Fetching page...")
            page = await session.fetch(url)
            
            # Wait a moment for dynamic content to be present
            await asyncio.sleep(2)
            
            logger.debug("Done fetching page!")
            
            html = ""
            if hasattr(page, "html_content"):
                html = page.html_content
            elif hasattr(page, "body"):
                html = page.body.decode("utf-8")
            elif hasattr(page, "text") and getattr(page, "text", ""):
                html = page.text
            
            videos = extract_from_urlebird(html)
            
            if not videos:
                logger.warning(f"Extraction failed for {niche} on Urlebird")

            return videos
            
    except Exception as e:
        logger.error(f"Failed to fetch {url}: {e}")
        return []
