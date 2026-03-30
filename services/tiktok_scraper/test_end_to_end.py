import asyncio
import logging
import traceback
from scraper import scrape_tiktok_hashtag

logging.basicConfig(level=logging.INFO)

async def main():
    try:
        videos = await scrape_tiktok_hashtag("gym")
        print(f"Extracted {len(videos)} videos:")
        for v in videos:
            print("-", v.video_id, v.author_username, v.description)
    except Exception as e:
        traceback.print_exc()

if __name__ == "__main__":
    asyncio.run(main())
