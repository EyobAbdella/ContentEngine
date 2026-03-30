import asyncio
from scrapling.fetchers import AsyncStealthySession

async def main():
    async with AsyncStealthySession(headless=True) as session:
        page = await session.fetch("https://www.tiktok.com/tag/gym")
        print(page)

if __name__ == "__main__":
    asyncio.run(main())
