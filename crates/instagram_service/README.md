# Instagram Service

A robust microservice for authenticating users and programmatically publishing Reels to Instagram, built with Rust and Axum. 

This service allows multiple users to connect their Instagram accounts directly via **Instagram Direct Login** (bypassing Facebook Pages) and stores their credentials safely in a SQLite database.

## Features

- **Instagram Direct Login:** Utilizes the new streamlined "Instagram Business Login" flow to get tokens without forcing users to link Facebook Pages manually.
- **Multi-Tenant System:** Fully supports multiple users using a clean SQlite token store powered by `sqlx`.
- **Automated Video Publishing:** Easy POST API to automatically upload and publish Reels to users' accounts.
- **Long-lived Sessions:** Automatically exchanges short-lived tokens for 60-day refreshable tokens.

---

## 🚀 Setup & Prerequisites

### 1. Meta Developer App Setup
You need a "Business" type app created in the [Meta Developer Dashboard](https://developers.facebook.com/).

Instead of standard Facebook Login, use the newer **Instagram Business Login** flow:
1. In your Meta Dashboard, set up the **Instagram Graph API**.
2. Grab the **Instagram App ID** and **Instagram App Secret** (not the Facebook app ones!).
3. Keep the "App Mode" in **Development** while building.
4. Ensure your app has access to the following standard permissions:
   - `instagram_basic`
   - `instagram_content_publish`
   - `pages_show_list`

> **Note:** Do NOT use permissions that start with `instagram_business_...` or require Tech Provider status, unless you have been verified by Meta as an agency.

### 2. Environment Variables

Create or update the `.env` file at the root of the project workspace (`ContentEngine/.env`) with your configuration:

```env
# The new Instagram App ID & Secret
INSTAGRAM_APP_ID=your_instagram_app_id
INSTAGRAM_APP_SECRET=your_instagram_app_secret

# Ensure this perfectly matches the URI in your Meta dashboard exactly
INSTAGRAM_REDIRECT_URI=http://localhost:3000/auth/instagram/callback

# (Optional) SQLite database path. Defaults to sqlite://instagram_users.db
DATABASE_URL=sqlite://instagram_users.db
```

---

## 🛠 Running the Service

The service runs independently inside the larger cargo workspace. 

Start the service locally:

```bash
cargo run -p instagram_service
```

The server will automatically create `instagram_users.db` and listen on `http://localhost:3000`.

---

## 📡 API Endpoints

### Authentication Flow

#### `GET /auth/instagram`
Initiates the OAuth process. Navigating to this URL redirects the user to Instagram's official login and consent screen.

#### `GET /auth/instagram/callback`
The callback endpoint matching your Meta App configuration. Meta redirects users here with an authorization code, which the backend exchanges for a long-lived access token and securely saves in the SQLite database.

#### `GET /auth/instagram/status`
Checks if the current session or a specific user has a valid active token.

**Query Parameters (Optional):**
- `ig_user_id` (string): The Instagram User ID to check. If omitted, checks the most recently added user.

**Response:**
```json
{
  "authenticated": true,
  "ig_username": "your_account",
  "ig_user_id": "1234567890",
  "token_valid": true
}
```

### Video Publishing

#### `POST /instagram/publish-reel`
Uploads and publishes a video as an Instagram Reel.

**JSON Payload:**
```json
{
  "video_url": "https://example.com/public-video-url.mp4",
  "caption": "Testing my automated reel! 🚀",
  "share_to_feed": true,
  "ig_user_id": "1234567890"  // Optional. Defaults to the first user if omitted.
}
```

> **Warning:** The `video_url` must be a public URL that Meta's servers can download directly. Localhost URLs will not work for uploads.

#### `GET /instagram/container-status`
Reel publishing on Instagram is a two-step process (uploading/processing, then publishing). The internal API automatically polls until the video is processed, but you can manually check the processing status of an Instagram Media Container using this endpoint if the upload timeouts.

**Query Parameters:**
- `container_id` (required, string)
- `ig_user_id` (optional, string)

---

## 🏗 Storage & Multi-Tenancy

Tokens are stored using standard `sqlx` inside a local SQLite database file (`instagram_users.db`). 

The database schema:
- `id`: Primary key
- `ig_user_id`: Unique Instagram User ID
- `ig_username`: The username (saved for UI display)
- `access_token`: The secure long-lived token
- `created_at` / `expires_in`: Lifetime metrics for token refresh monitoring.

To view or manage the users manually inside the DB:
```bash
sqlite3 instagram_users.db "SELECT * FROM instagram_users;"
```
