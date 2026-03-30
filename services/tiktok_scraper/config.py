import os

SCRAPER_PORT = int(os.environ.get("SCRAPER_PORT", 8100))
SCRAPER_TIMEOUT_MS = int(os.environ.get("SCRAPER_TIMEOUT_MS", 30000))
HEADLESS = os.environ.get("HEADLESS", "true").lower() == "true"
PROXY = os.environ.get("PROXY", None)
DISABLE_RESOURCES = True
