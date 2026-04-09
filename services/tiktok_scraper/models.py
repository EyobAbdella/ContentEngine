from pydantic import BaseModel
from typing import List

class ScrapedVideo(BaseModel):
    video_id: str
    author_username: str
    author_nickname: str
    description: str
    create_time: str
    view_count: int
    like_count: int
    comment_count: int
    share_count: int
    play_count: int
    video_url: str
    duration_secs: int
    hashtags: List[str]
