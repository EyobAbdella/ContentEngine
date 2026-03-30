import asyncio
import json
import logging
import traceback
from scrapling.fetchers import AsyncStealthySession

async def main():
    async with AsyncStealthySession(headless=True) as session:
        page = await session.fetch("https://www.tiktok.com/search?q=gym")
        await asyncio.sleep(5)
        
        # screenshot to debug
        try:
           await page.playwright_page.screenshot(path="screenshot.png")
           print("Saved screenshot.png")
        except AttributeError:
           print("Could not save screenshot")
        
        html = ""
        
        # safely get HTML string out of Scrapling page
        if hasattr(page, "html_content"): 
            html = page.html_content
        elif hasattr(page, "body"):
            html = page.body.decode("utf-8")
        elif hasattr(page, "text") and getattr(page, "text", ""):
            html = page.text
        
        print("HTML length:", len(html))
        
        with open("test_page.html", "w", encoding="utf-8") as f:
            f.write(html)
            
        if "__UNIVERSAL_DATA_FOR_REHYDRATION__" in html:
            print("Found rehydration script!")
        else:
            print("Could not find rehydration script.")

if __name__ == "__main__":
    asyncio.run(main())
