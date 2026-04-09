import asyncio
from scrapling.fetchers import AsyncStealthySession
from bs4 import BeautifulSoup

async def main():
    async with AsyncStealthySession(headless=True) as session:
        page = await session.fetch("https://urlebird.com/hash/gym/")
        if hasattr(page, "html_content"):
            html = page.html_content
        else:
            html = page.text
        soup = BeautifulSoup(html, "html.parser")
        cards = soup.select(".thumb")
        if cards:
            print(cards[0].prettify())
            
asyncio.run(main())
