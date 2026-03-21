# TikTok Service

A modular Rust backend for managing TikTok video uploads via the TikTok Content Posting API v2.

## Features

- **Multi-user Support**: Store and manage multiple TikTok accounts via SQLite.
- **OAuth2 Flow**: Complete TikTok Login Kit v2 integration with refresh tokens (365 days).
- **Automatic Token Refresh**: Access tokens (24h) are refreshed transparently before API calls.
- **Direct Video Upload**: Uses TikTok's `FILE_UPLOAD` method for reliable uploads.
- **Publish Status Tracking**: Poll the status of a video publish.
- **Video Listing**: List videos with engagement stats (views, likes, comments, shares).
- **Rate-Limit Aware**: Detects TikTok's daily upload cap (15 videos/day) and rate limits.

## Configuration

```env
TIKTOK_CLIENT_KEY=your_tiktok_client_key
TIKTOK_CLIENT_SECRET=your_tiktok_client_secret
TIKTOK_REDIRECT_URI=http://localhost:3002/auth/tiktok/callback   # optional
TIKTOK_SERVICE_PORT=3002                                          # optional
TIKTOK_DATABASE_URL=sqlite://tiktok_users.db                      # optional
```

## API Endpoints

### Authentication

#### Start OAuth Flow
`GET /auth/tiktok` → Redirects to TikTok consent screen.

#### Check Auth Status
`GET /auth/tiktok/status?open_id=...`
```json
{ "authenticated": true, "open_id": "...", "display_name": "User", "token_valid": true }
```

### Video Operations

#### Upload a Video
`POST /tiktok/upload` — `multipart/form-data`

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `video` | file | ✅ | MP4 video file |
| `title` | text | ✅ | Video title/caption |
| `open_id` | text | ❌ | Target TikTok account |
| `disable_comment` | text | ❌ | "true"/"false" |
| `disable_duet` | text | ❌ | "true"/"false" |
| `disable_stitch` | text | ❌ | "true"/"false" |

**cURL Example:**
```bash
curl -X POST http://localhost:3002/tiktok/upload \
  -F "video=@my_video.mp4" \
  -F "title=#viral #fyp"
```

**Response:**
```json
{ "success": true, "publish_id": "pub_12345" }
```

#### Check Publish Status
`GET /tiktok/publish-status?publish_id=pub_12345`
```json
{ "success": true, "publish_id": "pub_12345", "status": "PUBLISH_COMPLETE", "video_id": "vid_789" }
```

#### List Videos
`GET /tiktok/videos?max_count=10`
```json
{
  "success": true,
  "videos": [{ "id": "...", "title": "...", "view_count": 1500, "like_count": 200 }],
  "has_more": true,
  "cursor": 1234567890
}
```

## Error Categories

| Type | HTTP Code | Cause |
|------|-----------|-------|
| `validation_error` | 400 | Missing fields |
| `auth_error` | 401 | Not connected or token refresh failed |
| `rate_limited` | 429 | TikTok daily upload cap (15/day) |
| `tiktok_api_error` | 502 | Upstream TikTok API error |
