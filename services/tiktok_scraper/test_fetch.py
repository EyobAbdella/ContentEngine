import asyncio
from scraper import scrape_tiktok_hashtag

async def main():
    videos = await scrape_tiktok_hashtag("gym")
    print(f"Scraped {len(videos)} videos")
    if videos:
        v = videos[0]
        print(f"First video: ID={v.video_id}, author={v.author_username}, url={v.video_url}, desc={v.description[:30]}")

if __name__ == "__main__":
    asyncio.run(main())
