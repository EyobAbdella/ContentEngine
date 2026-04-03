export type JobStatus =
  | "queued"
  | "running"
  | "succeeded"
  | "failed"
  | "cancelled";

export type ErrorCode =
  | "validation_error"
  | "account_not_found"
  | "account_disabled"
  | "profile_missing"
  | "video_missing"
  | "session_expired"
  | "upload_timeout"
  | "publish_failed"
  | "captcha_detected"
  | "rate_limited"
  | "internal_error";

export interface PublishSettings {
  headless?: boolean;
  pre_publish_delay_ms?: number;
  post_publish_delay_ms?: number;
}

export interface AccountConfig {
  account_id: string;
  display_name: string;
  profile_path: string;
  enabled: boolean;
  cooldown_seconds?: number;
  notes?: string;
  tags?: string[];
  publish?: PublishSettings;
}

export interface AccountsDefaults {
  max_concurrent_posts?: number;
  min_delay_between_posts_ms?: number;
  max_delay_between_posts_ms?: number;
  job_timeout_ms?: number;
  navigation_timeout_ms?: number;
  upload_timeout_ms?: number;
  artifacts_dir?: string;
  screenshots_on_failure?: boolean;
}

export interface AccountsFile {
  accounts: AccountConfig[];
  defaults?: AccountsDefaults;
}

export interface PostRequest {
  video_path: string;
  caption: string;
  account_id: string;
}

export interface PostAcceptedResponse {
  job_id: string;
  status: "queued";
  account_id: string;
  message: string;
}

export interface JobError {
  code: ErrorCode;
  message: string;
  screenshot_path?: string;
  html_dump_path?: string;
}

export interface PublishResult {
  published_url?: string;
  confirmation_text?: string;
  screenshot_path?: string;
}

export interface PublishJob {
  job_id: string;
  status: JobStatus;
  account_id: string;
  video_path: string;
  caption: string;
  requested_at: string;
  started_at?: string;
  finished_at?: string;
  result?: PublishResult;
  error?: JobError;
}

export interface JobStatusResponse {
  job: PublishJob;
}

export interface HealthResponse {
  status: "ok";
  service: string;
  timestamp: string;
}

export interface AccountSummary {
  account_id: string;
  display_name: string;
  enabled: boolean;
  profile_path: string;
  profile_exists: boolean;
  cooldown_seconds?: number;
  notes?: string;
  tags?: string[];
}

export interface AccountsResponse {
  accounts: AccountSummary[];
}

export interface SessionCheckResponse {
  account_id: string;
  logged_in: boolean;
  message: string;
}

export interface ServiceConfig {
  port: number;
  host: string;
  node_env: string;
  profiles_root: string;
  accounts_config_path: string;
  log_level: string;
  log_dir: string;
  screenshot_on_failure: boolean;
  trace_on_failure: boolean;
  headless: boolean;
  slow_mo_ms: number;
  navigation_timeout_ms: number;
  action_timeout_ms: number;
  upload_timeout_ms: number;
  publish_timeout_ms: number;
  global_concurrency: number;
  default_cooldown_seconds: number;
  min_pre_post_delay_ms: number;
  max_pre_post_delay_ms: number;
  min_post_action_delay_ms: number;
  max_post_action_delay_ms: number;
  tiktok_base_url: string;
  tiktok_upload_url: string;
  internal_api_key?: string;
}

export interface PublishContext {
  job: PublishJob;
  account: AccountConfig;
  config: ServiceConfig;
}

export interface PosterArtifacts {
  screenshot_path?: string;
  html_dump_path?: string;
}

export interface PosterSuccess {
  ok: true;
  result: PublishResult;
}

export interface PosterFailure {
  ok: false;
  error: JobError;
}

export type PosterOutcome = PosterSuccess | PosterFailure;
