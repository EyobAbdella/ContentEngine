# Instagram OAuth + Reels Posting Backend

## Architecture

A new Rust crate `instagram_service` added to the workspace, using **Axum** (consistent with existing backend). It provides:

1. **OAuth2 Flow** – Facebook/Instagram login, token exchange, long-lived token storage
2. **Reels Publishing** – Two-step: create media container → publish
3. **Status Polling** – Check upload processing status before publishing

## API Endpoints

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/auth/instagram` | Redirects user to Facebook OAuth consent screen |
| `GET` | `/auth/instagram/callback` | Handles OAuth callback, exchanges code for tokens |
| `GET` | `/auth/instagram/status` | Check if user is authenticated |
| `POST` | `/instagram/publish-reel` | Publish a reel (video_url + caption) |
| `GET` | `/instagram/publish-status/:id` | Check media container processing status |

## OAuth Flow

1. User visits `GET /auth/instagram` → redirected to Facebook OAuth
2. Facebook redirects back to `/auth/instagram/callback?code=...`
3. Backend exchanges code → short-lived token → long-lived token (60 days)
4. Gets Instagram Business Account ID via Facebook Pages API
5. Stores tokens in `instagram_tokens.json`

## Reel Publishing Flow

1. `POST /instagram/publish-reel` with `{ "video_url": "https://...", "caption": "..." }`
2. Backend creates media container via `POST /{ig-user-id}/media?media_type=REELS&video_url=...`
3. Polls container status until ready
4. Publishes via `POST /{ig-user-id}/media_publish?creation_id=...`

## Environment Variables

```
INSTAGRAM_APP_ID=your_meta_app_id
INSTAGRAM_APP_SECRET=your_meta_app_secret
INSTAGRAM_REDIRECT_URI=http://localhost:3000/auth/instagram/callback
```
