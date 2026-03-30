#!/bin/bash
cd "$(dirname "$0")"
source venv/bin/activate
export SCRAPER_PORT=8100
python main.py
