# TikTok Short-Form Video Poster

A dedicated microservice for automatically publishing short-form videos to TikTok using browser automation with persistent account-specific browser profiles.

## Purpose

This service is the final publishing step in the broader ContentEngine pipeline. It receives already-prepared video content and posts it to TikTok without relying on the official TikTok posting API.

Instead of API-based upload, this service uses browser automation to open TikTok's web upload flow inside a persistent browser profile that is already logged in.

## Why This Service Exists

TikTok's official posting APIs are restricted and difficult to obtain for many use cases. This service avoids that limitation by using the web upload workflow directly.

Each TikTok account uses its own persistent browser profile, so the system can:

- reuse an existing logged-in session
- avoid repeated login flows
- isolate accounts from one another
- support multiple TikTok accounts safely

## Core Concept

Each TikTok account maps to a dedicated persistent browser profile directory.

Examples:

- `account_a` -> `profiles/account_a`
- `account_b` -> `profiles/account_b`
- `account_c` -> `profiles/account_c`

The service never manages usernames or passwords. A human logs in once manually using the correct profile. After that, the automation reuses the saved session state.

## Responsibilities

This service is responsible for:

- receiving TikTok post requests
- mapping `account_id` to the correct browser profile
- opening a persistent browser context
- navigating to the TikTok upload page
- uploading the provided video file
- setting the caption
- publishing the video
- returning a structured success or failure response
- enforcing one-at-a-time posting behavior
- recording logs and debug artifacts

This service is not responsible for:

- generating videos
- generating captions
- scheduling content strategy
- managing TikTok login credentials
- scraping TikTok content
- handling general social media orchestration across all platforms

## Recommended Technology Stack

- **Runtime:** Node.js
- **Language:** TypeScript
- **Automation:** Playwright
- **HTTP Server:** Express or Fastify
- **Validation:** Zod
- **Logging:** Pino or Winston

## Proposed Project Structure

```text
services/post_on_tiktok/
├── README.md
├── package.json
├── tsconfig.json
├── .env.example
├── .gitignore
├── config/
│   └── accounts.example.json
├── logs/
├── profiles/
└── src/
    ├── main.ts
    ├── server.ts
    ├── config.ts
    ├── accounts.ts
    ├── queue.ts
    ├── logger.ts
    ├── types.ts
    ├── routes/
    │   └── post.ts
    └── playwright/
        ├── poster.ts
        └── selectors.ts
```

## High-Level Architecture

### Service Boundary

This service should be a standalone internal microservice under `services/`.

Other parts of ContentEngine can call it through HTTP or another internal transport.

### Suggested Integration Pattern

- upstream service prepares the video and caption
- upstream service sends a post request to this service
- this service performs the TikTok upload and publish workflow
- this service returns a structured result
- upstream orchestration persists or reacts to the result

## Account Model

Each configured account should have:

- `account_id`
- `display_name`
- `profile_path`
- `enabled`
- `cooldown_seconds` optional
- `notes` optional

Example:

```json
[
  {
    "account_id": "fitness_main",
    "display_name": "Fitness Main",
    "profile_path": "./profiles/fitness_main",
    "enabled": true,
    "cooldown_seconds": 180
  }
]
```

## Request Contract

### `POST /post`

Publishes a video to TikTok using the requested account profile.

#### Request body

```json
{
  "video_path": "/absolute/or/relative/path/to/video.mp4",
  "caption": "My TikTok caption here",
  "account_id": "fitness_main"
}
```

#### Response body

```json
{
  "job_id": "job_123",
  "status": "queued",
  "account_id": "fitness_main",
  "message": "Post request accepted"
}
```

### Additional Recommended Endpoints

#### `GET /health`

Basic liveness check.

#### `GET /accounts`

Lists configured TikTok accounts and whether their profile path exists.

#### `POST /accounts/:id/check-session`

Opens the profile and checks whether TikTok still appears logged in.

#### `GET /jobs/:job_id`

Returns the status of a publish request.

## Posting Workflow

1. Receive a request to post a video.
2. Validate the input payload.
3. Confirm the target account exists and is enabled.
4. Confirm the browser profile path exists.
5. Confirm the video file exists.
6. Place the request in the posting queue.
7. Wait until the global lock is available.
8. Apply any required cooldown delay.
9. Launch a Playwright persistent browser context using the selected profile.
10. Navigate to the TikTok upload page.
11. Upload the video.
12. Wait for upload and processing readiness.
13. Insert the caption.
14. Validate that publish is possible.
15. Click publish.
16. Wait for a success signal or redirect.
17. Save logs and screenshots.
18. Close the browser.
19. Return structured success or failure metadata.

## Browser Automation Strategy

### Persistent Context

The service must use a persistent browser context instead of an incognito session.

That allows each account to retain:

- cookies
- local storage
- session state
- browser continuity

### Session Bootstrap

Initial login is manual:

1. start the service or a helper script in headed mode
2. open the account's profile directory
3. log into TikTok manually
4. close the browser
5. reuse the same profile directory for future automated posts

### Stability Principles

- keep selectors centralized in one file
- add screenshot capture on each major failure
- prefer explicit waits over blind fixed sleeps
- detect session-expired states clearly
- support fallback selectors where practical

## Queueing and Concurrency

To reduce detection risk and profile conflicts:

- only one TikTok post should run at a time
- only one process should use a specific profile at a time
- add delays between posts
- optionally add per-account cooldown tracking

### Minimum Queue Policy

- global concurrency: `1`
- queue requests in memory for MVP
- reject or defer duplicate requests if needed

### Future Queue Improvements

- persistent job storage
- retry scheduling
- priority handling
- dead-letter queue for repeated failures

## Error Handling

The service should return structured failure categories such as:

- `validation_error`
- `account_not_found`
- `account_disabled`
- `profile_missing`
- `video_missing`
- `session_expired`
- `upload_timeout`
- `publish_failed`
- `captcha_detected`
- `rate_limited`
- `internal_error`

Each failure should capture:

- error code
- human-readable message
- timestamp
- account id
- job id
- screenshot path if available

## Logging and Debugging

At minimum, log:

- incoming request metadata
- selected account id
- selected profile path
- browser launch
- page navigation
- upload start
- upload completion
- caption insertion
- publish attempt
- success or failure
- total duration

Recommended debug artifacts:

- screenshot before upload
- screenshot after upload
- screenshot before publish
- screenshot on failure
- HTML dump on failure if useful

## Security Considerations

- do not store TikTok passwords
- restrict service access to internal callers only
- validate incoming file paths carefully
- never allow unrestricted file system reads based on untrusted input
- treat profile directories as sensitive session assets
- avoid logging secrets or full sensitive local paths unnecessarily

## Risks

### 1. TikTok UI changes

Because this depends on browser automation, selector changes are a major risk.

Mitigation:

- centralize selectors
- maintain fallback selectors
- keep page interaction logic isolated

### 2. Session expiry

Persistent sessions may still expire.

Mitigation:

- add a session-check route
- fail with a clear reauthentication-required result
- document manual re-login steps

### 3. Bot detection or captcha

TikTok may challenge automated behavior.

Mitigation:

- one-at-a-time posting
- stable persistent profiles
- human-like delays between actions
- avoid unnecessary scale

### 4. Upload processing delays

TikTok may take time to process the uploaded video.

Mitigation:

- wait for publish-ready conditions
- use explicit timeouts
- differentiate upload timeout from other failures

## Implementation Plan

## Phase 1: Service Scaffold

Create the service structure and base runtime:

- initialize Node.js + TypeScript project
- add Playwright
- add HTTP server
- add request validation
- add logging
- add config loader
- add accounts config support

### Deliverable

A runnable service with health endpoint and project structure in place.

## Phase 2: Single-Account MVP

Build the first working end-to-end publish path:

- launch persistent browser context
- navigate to TikTok upload
- upload a video
- fill caption
- click publish
- return status
- save screenshots on failure

### Deliverable

One account can publish one prepared video successfully.

## Phase 3: Multi-Account Support

Expand to account-aware operation:

- add `account_id` mapping
- support multiple profile directories
- validate account configuration
- add account listing endpoint
- add session checking endpoint

### Deliverable

The service can publish to multiple TikTok accounts, each with its own isolated profile.

## Phase 4: Queue and Cooldowns

Add safer operational controls:

- global posting lock
- in-memory queue
- configurable delay between posts
- optional per-account cooldown

### Deliverable

Posting is serialized and more resistant to detection or overlap issues.

## Phase 5: Integration with ContentEngine

Connect the service into the broader system:

- define internal request contract
- let upstream Rust services call this service
- optionally add job status persistence in the caller
- unify this into the final publishing pipeline

### Deliverable

ContentEngine can treat this service as the TikTok publishing backend.

## Phase 6: Hardening and Observability

Improve reliability:

- structured error codes
- more robust selectors
- HTML dump on failure
- better timeout handling
- job tracking endpoint
- clearer logging
- optional metrics

### Deliverable

A production-ready internal poster service with debuggable behavior.

## Recommended MVP Scope

To avoid overbuilding, the initial version should only include:

- `POST /post`
- `GET /health`
- account config file
- one-at-a-time in-memory queue
- persistent browser profile launch
- upload + caption + publish
- screenshot capture on failure

That is enough to prove the concept before adding deeper scheduling and persistence layers.

## Success Criteria

This project is successful when:

- the service can receive `video_path`, `caption`, and `account_id`
- it opens the correct persistent profile
- it uploads and publishes the video successfully
- it does not require manual login during normal posting
- only one post runs at a time
- failures are diagnosable through logs and screenshots

## Operational Notes

- keep one browser profile per TikTok account
- do not share profile directories between accounts
- do not run multiple parallel uploads against the same service instance
- use headed mode during development and debugging
- consider headless mode only after the flow is stable

## Future Enhancements

Possible future additions:

- persistent job storage
- job retry policy
- webhook callback on completion
- scheduler integration
- proxy support
- multi-instance coordination with distributed locking
- richer publish result metadata
- audit trail for account activity

## Summary

This service is designed as a focused, internal TikTok publishing microservice that uses Playwright and persistent browser profiles to automate the final upload step in ContentEngine.

It complements the existing system by handling the one part TikTok's official API makes difficult: direct video posting.

The initial goal is not broad platform complexity. The initial goal is a reliable, controlled, debuggable TikTok post flow for pre-prepared short-form videos.