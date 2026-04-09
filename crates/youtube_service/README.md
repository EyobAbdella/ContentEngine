# YouTube Service

A modular Rust backend for managing multiple YouTube channels, handling OAuth2 authentication, video uploads (resumable), metadata management, and basic analytics.

## Features

- **Multi-user Support**: Store and manage multiple YouTube channels independently.
- **OAuth2 Flow**: Complete Google OAuth2 integration with offline access (refresh tokens).
- **Automatic Token Refresh**: Transparently handles expired access tokens before API calls.
- **Resumable Video Uploads**: Efficiently uploads large video files using YouTube's resumable protocol.
- **Metadata Management**: Update video titles, descriptions, and tags.
- **Basic Analytics**: Retrieve view count, subscriber count, and video count per channel.
- **Quota Aware**: Detects and handles YouTube API rate limits (quota errors).

## Configuration

Required environment variables:

```env
# Google Cloud Console Credentials
YOUTUBE_CLIENT_ID=your-client-id.apps.googleusercontent.com
YOUTUBE_CLIENT_SECRET=your-client-secret

# Optional Settings
YOUTUBE_REDIRECT_URI=http://localhost:3001/auth/youtube/callback
YOUTUBE_SERVICE_PORT=3001
YOUTUBE_DATABASE_URL=sqlite://youtube_users.db
```

## API Documentation

The service runs on `http://localhost:3001` by default.

---

### 1. Authentication Flow

#### **Step 1: Get Authorization URL**
Redirect the user to this endpoint to start the Google OAuth2 flow.
- **Endpoint**: `GET /auth/youtube`
- **Response**: `307 Temporary Redirect` to Google's consent screen.

#### **Step 2: Check Connection Status**
Verify if a channel is already connected and authenticated.
- **Endpoint**: `GET /auth/youtube/status`
- **Query Params**:
  - `channel_id` (optional): Specific channel to check. Defaults to the most recently active.
- **Response**:
```json
{
  "authenticated": true,
  "channel_id": "UC...",
  "channel_title": "My Awesome Channel",
  "token_valid": true
}
```

---

### 2. Video Operations

#### **Upload a Video**
Uploads a video file and sets its initial metadata.
- **Endpoint**: `POST /youtube/upload`
- **Content-Type**: `multipart/form-data`
- **Parameters**:
  - `video` (file): The `.mp4`/`.mov` video file.
  - `title` (text): The title of the video.
  - `description` (text, optional): Video description.
  - `privacy` (text): `private`, `unlisted`, or `public`.
  - `tags` (text, optional): Comma-separated list (e.g., `tag1,tag2`).
  - `channel_id` (text, optional): Upload as a specific channel.

**Example Payload (cURL)**:
```bash
curl -X POST http://localhost:3001/youtube/upload \
  -F "video=@my_video.mp4" \
  -F "title=Amazing Rust Tutorial" \
  -F "description=Learn Rust in 5 minutes" \
  -F "privacy=unlisted" \
  -F "tags=rust,coding,tutorial"
```

**Success Response**:
```json
{
  "success": true,
  "video_id": "vID_12345",
  "title": "Amazing Rust Tutorial"
}
```

---

#### **Update Video Metadata**
Edit the title, description, or tags of an existing video.
- **Endpoint**: `PUT /youtube/videos`
- **Content-Type**: `application/json`
- **Payload**:
```json
{
  "video_id": "vID_12345",
  "title": "New Updated Title",
  "description": "Updated description text...",
  "tags": ["new", "tags", "list"],
  "channel_id": "UC..."
}
```

---

#### **List Videos**
Retrieve videos owned by the authenticated channel.
- **Endpoint**: `GET /youtube/videos`
- **Query Params**:
  - `channel_id` (optional)
  - `max_results` (default: 10)
  - `page_token` (for pagination)
- **Response**: Includes statistics (views, likes) and status.

---

### 3. Analytics

#### **Channel Analytics**
Get the current snapshot of channel performance.
- **Endpoint**: `GET /youtube/analytics`
- **Query Params**: `channel_id` (optional)
- **Response**:
```json
{
  "success": true,
  "channel": {
    "id": "UC...",
    "title": "Channel Name",
    "statistics": {
      "view_count": "15000",
      "subscriber_count": "450",
      "video_count": "12"
    }
  }
}
```

## Error Categories

Responses use `AppError` and include a structured JSON body on failure:

| Type | HTTP Code | Cause |
|------|-----------|-------|
| `validation_error` | 400 | Missing required fields or invalid values. |
| `auth_error` | 401 | Not connected or token refresh failed. |
| `rate_limited` | 429 | YouTube API quota exceeded for the day. |
| `youtube_api_error` | 502 | Upstream error from YouTube Data API. |
