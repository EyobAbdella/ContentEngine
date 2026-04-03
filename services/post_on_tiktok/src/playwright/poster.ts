import fs from "node:fs/promises";
import path from "node:path";
import { chromium, type BrowserContext, type Page } from "playwright";
import type { AppConfig } from "../config.js";
import type { TikTokAccount } from "../accounts.js";
import type { QueueJobRecord, QueueJobResult } from "../queue.js";
import { logger } from "../logger.js";
import { TIKTOK_SELECTORS } from "./selectors.js";

type PosterRuntime = {
  artifactsDir: string;
  screenshotOnFailure: boolean;
};

type ArtifactBundle = {
  directory: string;
  screenshots: string[];
  htmlDumps: string[];
};

const sleep = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms));

export class TikTokPoster {
  constructor(private readonly config: AppConfig) {}

  async run(
    job: QueueJobRecord,
    account: TikTokAccount,
  ): Promise<QueueJobResult> {
    const artifacts = this.createArtifacts(job.jobId, this.config.paths.logDir);

    let context: BrowserContext | undefined;
    let page: Page | undefined;

    try {
      await this.ensureVideoExists(job.input.videoPath);
      await this.ensureProfileDirExists(account.profile_path);

      logger.info(
        {
          jobId: job.jobId,
          accountId: account.account_id,
          videoPath: job.input.videoPath,
          profilePath: account.profile_path,
        },
        "Starting Playwright TikTok poster scaffold",
      );

      context = await chromium.launchPersistentContext(account.profile_path, {
        headless: account.publish?.headless ?? this.config.browser.headless,
        slowMo: this.config.browser.slowMoMs,
        viewport: { width: 1440, height: 960 },
      });

      context.setDefaultNavigationTimeout(
        this.config.browser.navigationTimeoutMs,
      );
      context.setDefaultTimeout(this.config.browser.actionTimeoutMs);

      page = context.pages()[0] ?? (await context.newPage());

      await this.navigateToUpload(page);
      await this.captureStep(page, artifacts, "upload-page");

      const sessionExpired = await this.isSessionExpired(page);
      if (sessionExpired) {
        throw new Error(
          "session_expired: TikTok login appears to be required for this profile",
        );
      }

      await this.randomDelay(
        this.config.queue.minPrePostDelayMs,
        this.config.queue.maxPrePostDelayMs,
      );

      await this.prepareUploadInput(page);
      await this.captureStep(page, artifacts, "pre-upload");

      return {
        success: false,
        message:
          "Playwright poster scaffold is created, but the live upload/caption/publish flow still needs site-specific selector verification against TikTok.",
        errorCode: "publish_failed",
        artifacts: [...artifacts.screenshots, ...artifacts.htmlDumps],
      };
    } catch (error) {
      const message =
        error instanceof Error ? error.message : "Unknown poster error";

      logger.error(
        {
          err: error,
          jobId: job.jobId,
          accountId: account.account_id,
        },
        "Playwright TikTok poster scaffold failed",
      );

      if (page && this.config.logging.screenshotOnFailure) {
        await this.captureFailureArtifacts(page, artifacts);
      }

      return {
        success: false,
        message,
        errorCode: this.classifyError(message),
        artifacts: [...artifacts.screenshots, ...artifacts.htmlDumps],
      };
    } finally {
      await context?.close().catch((closeError: unknown) => {
        logger.warn(
          {
            err: closeError,
            jobId: job.jobId,
          },
          "Failed to close Playwright context cleanly",
        );
      });
    }
  }

  private async navigateToUpload(page: Page): Promise<void> {
    await page.goto(this.config.tiktok.uploadUrl, {
      waitUntil: "domcontentloaded",
      timeout: this.config.browser.navigationTimeoutMs,
    });

    await page
      .waitForLoadState("networkidle", {
        timeout: Math.min(this.config.browser.navigationTimeoutMs, 20_000),
      })
      .catch(() => {
        logger.warn(
          "Network idle wait timed out on TikTok upload page; continuing with selector checks",
        );
      });

    await page.waitForSelector(TIKTOK_SELECTORS.pageReady.join(", "), {
      timeout: this.config.browser.navigationTimeoutMs,
      state: "visible",
    });
  }

  private async isSessionExpired(page: Page): Promise<boolean> {
    return this.anySelectorVisible(page, TIKTOK_SELECTORS.loginIndicators);
  }

  private async prepareUploadInput(page: Page): Promise<void> {
    await this.findFirstExistingLocator(page, TIKTOK_SELECTORS.fileInputs);
  }

  private async findFirstExistingLocator(
    page: Page,
    selectors: readonly string[],
  ) {
    for (const selector of selectors) {
      const locator = page.locator(selector).first();
      const count = await locator.count();

      if (count > 0) {
        return locator;
      }
    }

    throw new Error(
      `validation_error: unable to find any matching selector from [${selectors.join(", ")}]`,
    );
  }

  private async anySelectorVisible(
    page: Page,
    selectors: readonly string[],
  ): Promise<boolean> {
    for (const selector of selectors) {
      const locator = page.locator(selector).first();
      const count = await locator.count();

      if (count === 0) {
        continue;
      }

      const visible = await locator.isVisible().catch(() => false);
      if (visible) {
        return true;
      }
    }

    return false;
  }

  private async ensureVideoExists(videoPath: string): Promise<void> {
    try {
      const stats = await fs.stat(videoPath);
      if (!stats.isFile()) {
        throw new Error("not_a_file");
      }
    } catch {
      throw new Error(
        `video_missing: video file does not exist at ${videoPath}`,
      );
    }
  }

  private async ensureProfileDirExists(profilePath: string): Promise<void> {
    try {
      const stats = await fs.stat(profilePath);
      if (!stats.isDirectory()) {
        throw new Error("not_a_directory");
      }
    } catch {
      throw new Error(
        `profile_missing: browser profile directory does not exist at ${profilePath}`,
      );
    }
  }

  private createArtifacts(jobId: string, rootDir: string): ArtifactBundle {
    return {
      directory: path.resolve(rootDir, jobId),
      screenshots: [],
      htmlDumps: [],
    };
  }

  private async captureStep(
    page: Page,
    artifacts: ArtifactBundle,
    name: string,
  ): Promise<void> {
    await fs.mkdir(artifacts.directory, { recursive: true });

    const screenshotPath = path.join(artifacts.directory, `${name}.png`);
    await page.screenshot({ path: screenshotPath, fullPage: true });
    artifacts.screenshots.push(screenshotPath);
  }

  private async captureHtmlDump(
    page: Page,
    artifacts: ArtifactBundle,
    name: string,
  ): Promise<void> {
    await fs.mkdir(artifacts.directory, { recursive: true });

    const htmlPath = path.join(artifacts.directory, `${name}.html`);
    const html = await page.content();
    await fs.writeFile(htmlPath, html, "utf8");
    artifacts.htmlDumps.push(htmlPath);
  }

  private async captureFailureArtifacts(
    page: Page,
    artifacts: ArtifactBundle,
  ): Promise<void> {
    const stamp = new Date().toISOString().replace(/[:.]/g, "-");
    await this.captureStep(page, artifacts, `failure-${stamp}`);
    await this.captureHtmlDump(page, artifacts, `failure-${stamp}`);
  }

  private async randomDelay(minMs: number, maxMs: number): Promise<void> {
    if (minMs < 0 || maxMs < 0 || maxMs < minMs) {
      return;
    }

    const delay = Math.floor(Math.random() * (maxMs - minMs + 1)) + minMs;
    await sleep(delay);
  }

  private classifyError(message: string): string {
    if (message.startsWith("validation_error")) return "validation_error";
    if (message.startsWith("profile_missing")) return "profile_missing";
    if (message.startsWith("video_missing")) return "video_missing";
    if (message.startsWith("session_expired")) return "session_expired";
    return "internal_error";
  }
}
