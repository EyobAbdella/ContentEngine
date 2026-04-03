import path from "node:path";
import { config as loadEnv } from "dotenv";
import { z } from "zod";

loadEnv();

const envSchema = z.object({
  PORT: z.coerce.number().int().positive().default(3105),
  HOST: z.string().min(1).default("127.0.0.1"),
  NODE_ENV: z
    .enum(["development", "test", "production"])
    .default("development"),

  PROFILES_ROOT: z.string().min(1).default("./profiles"),
  ACCOUNTS_CONFIG_PATH: z
    .string()
    .min(1)
    .default("./config/accounts.example.json"),

  LOG_LEVEL: z.string().min(1).default("info"),
  LOG_DIR: z.string().min(1).default("./logs"),
  SCREENSHOT_ON_FAILURE: z.coerce.boolean().default(true),
  TRACE_ON_FAILURE: z.coerce.boolean().default(false),

  HEADLESS: z.coerce.boolean().default(false),
  SLOW_MO_MS: z.coerce.number().int().min(0).default(150),
  NAVIGATION_TIMEOUT_MS: z.coerce.number().int().positive().default(60_000),
  ACTION_TIMEOUT_MS: z.coerce.number().int().positive().default(30_000),
  UPLOAD_TIMEOUT_MS: z.coerce.number().int().positive().default(300_000),
  PUBLISH_TIMEOUT_MS: z.coerce.number().int().positive().default(180_000),

  GLOBAL_CONCURRENCY: z.coerce.number().int().positive().default(1),
  DEFAULT_COOLDOWN_SECONDS: z.coerce.number().int().min(0).default(900),
  MIN_PRE_POST_DELAY_MS: z.coerce.number().int().min(0).default(3_000),
  MAX_PRE_POST_DELAY_MS: z.coerce.number().int().min(0).default(9_000),
  MIN_POST_ACTION_DELAY_MS: z.coerce.number().int().min(0).default(800),
  MAX_POST_ACTION_DELAY_MS: z.coerce.number().int().min(0).default(2_200),

  TIKTOK_BASE_URL: z.string().url().default("https://www.tiktok.com"),
  TIKTOK_UPLOAD_URL: z.string().url().default("https://www.tiktok.com/upload"),

  HTTP_PROXY: z.string().optional().default(""),
  HTTPS_PROXY: z.string().optional().default(""),

  INTERNAL_API_KEY: z.string().optional().default(""),
});

export type AppConfig = {
  server: {
    port: number;
    host: string;
    nodeEnv: "development" | "test" | "production";
  };
  paths: {
    serviceRoot: string;
    profilesRoot: string;
    accountsConfigPath: string;
    logDir: string;
  };
  browser: {
    headless: boolean;
    slowMoMs: number;
    navigationTimeoutMs: number;
    actionTimeoutMs: number;
    uploadTimeoutMs: number;
    publishTimeoutMs: number;
  };
  queue: {
    globalConcurrency: number;
    defaultCooldownSeconds: number;
    minPrePostDelayMs: number;
    maxPrePostDelayMs: number;
    minPostActionDelayMs: number;
    maxPostActionDelayMs: number;
  };
  logging: {
    level: string;
    screenshotOnFailure: boolean;
    traceOnFailure: boolean;
  };
  tiktok: {
    baseUrl: string;
    uploadUrl: string;
  };
  network: {
    httpProxy?: string;
    httpsProxy?: string;
  };
  security: {
    internalApiKey?: string;
  };
};

function resolveFromCwd(inputPath: string): string {
  return path.isAbsolute(inputPath)
    ? inputPath
    : path.resolve(process.cwd(), inputPath);
}

function assertDelayRange(
  minValue: number,
  maxValue: number,
  label: string,
): void {
  if (minValue > maxValue) {
    throw new Error(
      `${label} is invalid: minimum value cannot be greater than maximum value.`,
    );
  }
}

function buildConfig(): AppConfig {
  const env = envSchema.parse(process.env);

  assertDelayRange(
    env.MIN_PRE_POST_DELAY_MS,
    env.MAX_PRE_POST_DELAY_MS,
    "Pre-post delay range",
  );

  assertDelayRange(
    env.MIN_POST_ACTION_DELAY_MS,
    env.MAX_POST_ACTION_DELAY_MS,
    "Post-action delay range",
  );

  return {
    server: {
      port: env.PORT,
      host: env.HOST,
      nodeEnv: env.NODE_ENV,
    },
    paths: {
      serviceRoot: process.cwd(),
      profilesRoot: resolveFromCwd(env.PROFILES_ROOT),
      accountsConfigPath: resolveFromCwd(env.ACCOUNTS_CONFIG_PATH),
      logDir: resolveFromCwd(env.LOG_DIR),
    },
    browser: {
      headless: env.HEADLESS,
      slowMoMs: env.SLOW_MO_MS,
      navigationTimeoutMs: env.NAVIGATION_TIMEOUT_MS,
      actionTimeoutMs: env.ACTION_TIMEOUT_MS,
      uploadTimeoutMs: env.UPLOAD_TIMEOUT_MS,
      publishTimeoutMs: env.PUBLISH_TIMEOUT_MS,
    },
    queue: {
      globalConcurrency: env.GLOBAL_CONCURRENCY,
      defaultCooldownSeconds: env.DEFAULT_COOLDOWN_SECONDS,
      minPrePostDelayMs: env.MIN_PRE_POST_DELAY_MS,
      maxPrePostDelayMs: env.MAX_PRE_POST_DELAY_MS,
      minPostActionDelayMs: env.MIN_POST_ACTION_DELAY_MS,
      maxPostActionDelayMs: env.MAX_POST_ACTION_DELAY_MS,
    },
    logging: {
      level: env.LOG_LEVEL,
      screenshotOnFailure: env.SCREENSHOT_ON_FAILURE,
      traceOnFailure: env.TRACE_ON_FAILURE,
    },
    tiktok: {
      baseUrl: env.TIKTOK_BASE_URL,
      uploadUrl: env.TIKTOK_UPLOAD_URL,
    },
    network: {
      ...(env.HTTP_PROXY ? { httpProxy: env.HTTP_PROXY } : {}),
      ...(env.HTTPS_PROXY ? { httpsProxy: env.HTTPS_PROXY } : {}),
    },
    security: {
      ...(env.INTERNAL_API_KEY ? { internalApiKey: env.INTERNAL_API_KEY } : {}),
    },
  };
}

export const appConfig = buildConfig();

export function getConfig(): AppConfig {
  return appConfig;
}
