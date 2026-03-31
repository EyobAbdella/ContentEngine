import json
import logging
from typing import List
from models import ScrapedVideo

logger = logging.getLogger(__name__)

def find_key(data, key):
    """Recursively search for a key in a dictionary or list."""
    if isinstance(data, dict):
        if key in data:
            return data[key]
        for k, v in data.items():
            result = find_key(v, key)
            if result is not None:
                return result
    elif isinstance(data, list):
        for item in data:
            result = find_key(item, key)
            if result is not None:
                return result
    return None

import re

def extract_from_rehydration(page) -> List[ScrapedVideo]:
    videos = []
    
    html = ""
    if hasattr(page, "html_content"):
        html = page.html_content
    elif hasattr(page, "body"):
        html = page.body.decode("utf-8")
    elif hasattr(page, "text") and getattr(page, "text", ""):
        html = page.text
        
    if not html:
        return videos
        
    # Find the script tag containing __UNIVERSAL_DATA_FOR_REHYDRATION__
    # TikTok changed this to id="__UNIVERSAL_DATA_FOR_REHYDRATION__" with application/json
    match = re.search(r'<script[^>]*__UNIVERSAL_DATA_FOR_REHYDRATION__[^>]*>(.*?)</script>', html, re.DOTALL)
    if not match:
        match = re.search(r'__UNIVERSAL_DATA_FOR_REHYDRATION__.*?=(.*?);</script>', html, re.DOTALL)

    if match:
        json_str = match.group(1).strip()
        try:
            data = json.loads(json_str)
            item_module = find_key(data, 'ItemModule')
            
            if item_module:
                for vid, v_data in item_module.items():
                    try:
                        stats = v_data.get('stats', {})
                        video_info = v_data.get('video', {})
                        
                        author_data = v_data.get('author')
                        author_username = ""
                        author_nickname = ""
                        
                        if isinstance(author_data, dict):
                            author_username = author_data.get('uniqueId', '')
                            author_nickname = author_data.get('nickname', '')
                        else:
                            author_username = str(author_data or '')
                        import datetime
                        try:
                            ts = int(v_data.get('createTime', 0))
                            formatted_time = datetime.datetime.fromtimestamp(ts).strftime('%Y-%m-%d %H:%M:%S') if ts else ""
                        except Exception:
                            formatted_time = ""

                        videos.append(ScrapedVideo(
                            video_id=str(v_data.get('id', vid)),
                            author_username=author_username,
                            author_nickname=author_nickname,
                            description=v_data.get('desc', ''),
                            create_time=formatted_time,
                            view_count=int(stats.get('playCount', 0)),
                            like_count=int(stats.get('diggCount', 0)),
                            comment_count=int(stats.get('commentCount', 0)),
                            share_count=int(stats.get('shareCount', 0)),
                            play_count=int(stats.get('playCount', 0)),
                            video_url=f"https://www.tiktok.com/@{author_username}/video/{vid}" if author_username else "",
                            duration_secs=int(video_info.get('duration', 0)),
                            hashtags=[h.get('hashtagName', '') for h in v_data.get('challenges', [])]
                        ))
                    except Exception as e:
                        logger.error(f"Error parsing video item {vid}: {e}")
            
            if videos:
                logger.info(f"Extracted {len(videos)} videos from rehydration JSON")
                return videos

        except Exception as e:
            logger.error(f"Failed to parse rehydration JSON: {e}")
            
    return videos

def parse_fuzzy_time(time_str: str) -> int:
    from datetime import datetime, timedelta
    import re
    
    time_str = time_str.strip().lower()
    now = datetime.now()
    try:
        num_match = re.search(r'\d+', time_str)
        num = int(num_match.group(0)) if num_match else 1
        
        if "sec" in time_str:
            return int((now - timedelta(seconds=num)).timestamp())
        elif "min" in time_str:
            return int((now - timedelta(minutes=num)).timestamp())
        elif "hour" in time_str:
            return int((now - timedelta(hours=num)).timestamp())
        elif "day" in time_str:
            return int((now - timedelta(days=num)).timestamp())
        elif "week" in time_str:
            return int((now - timedelta(weeks=num)).timestamp())
        elif "month" in time_str:
            return int((now - timedelta(days=num*30)).timestamp())
        elif "year" in time_str:
            return int((now - timedelta(days=num*365)).timestamp())
        elif "ago" in time_str:
            return int(now.timestamp())
    except Exception:
        pass
    return 0

def extract_from_urlebird(html: str) -> List[ScrapedVideo]:
    from bs4 import BeautifulSoup
    import re
    
    videos = []
    soup = BeautifulSoup(html, "html.parser")
    cards = soup.select(".thumb")
    
    for card in cards:
        try:
            author_tag = card.select_one(".author-name a")
            author_username = author_tag.text.strip().lstrip('@') if author_tag else ""
            
            video_link_tag = card.select_one("div.info3 > a")
            video_url = video_link_tag.get("href", "") if video_link_tag else ""
            
            # extract video id from url: https://urlebird.com/video/7623021745305341204/
            vid_match = re.search(r'/video/(\d+)/?$', video_url)
            vid = vid_match.group(1) if vid_match else ""
            
            if not vid:
                continue
                
            desc_tag = card.select_one("div.info3 > a > span")
            desc = desc_tag.text.strip() if desc_tag else ""
            
            # stats
            play_count = 0
            like_count = 0
            comment_count = 0
            create_time = 0
            
            stats_div = card.select_one(".stats")
            if stats_div:
                for span in stats_div.select("span"):
                    text = span.text.strip()
                    clean_text = text.replace(',', '')
                    if span.select_one(".fa-play"):
                        play_count = int("".join([c for c in clean_text if c.isdigit()]) or 0)
                    elif span.select_one(".fa-heart"):
                        like_count = int("".join([c for c in clean_text if c.isdigit()]) or 0)
                    elif span.select_one(".fa-comment"):
                        comment_count = int("".join([c for c in clean_text if c.isdigit()]) or 0)
            try:
                import datetime
                create_timestamp = int(vid) >> 32
                create_time_str = datetime.datetime.fromtimestamp(create_timestamp).strftime('%Y-%m-%d %H:%M:%S')
            except Exception:
                create_time_str = ""

            videos.append(ScrapedVideo(
                video_id=vid,
                author_username=author_username,
                author_nickname=author_username,
                description=desc,
                create_time=create_time_str,
                view_count=play_count,
                like_count=like_count,
                comment_count=comment_count,
                share_count=0,
                play_count=play_count,
                video_url=f"https://www.tiktok.com/@{author_username}/video/{vid}",
                duration_secs=0,
                hashtags=[word.strip('#') for word in desc.split() if word.startswith('#')]
            ))
        except Exception as e:
            logger.error(f"Error parsing urlebird video item: {e}", exc_info=True)
            
    if videos:
        logger.info(f"Extracted {len(videos)} videos from Urlebird DOM")
        return videos
        
    return videos
