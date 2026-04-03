import fs from "node:fs/promises";
import path from "node:path";
import {
  chromium,
  type BrowserContext,
  type Frame,
  type Locator,
  type Page,
} from "playwright";

import type { AppConfig } from "../config.js";
import type { TikTokAccount } from "../accounts.js";
import type { QueueJobRecord, QueueJobResult } from "../queue.js";
import { logger } from "../logger.js";
import { TIKTOK_SELECTORS } from "./selectors.js";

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
        "Starting TikTok publish workflow",
      );

      context = await chromium.launchPersistentContext(account.profile_path, {
        channel: "chrome",
        headless: account.publish?.headless ?? this.config.browser.headless,
        slowMo: this.config.browser.slowMoMs,
        viewport: null,
        args: ["--start-maximized"],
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

      await this.dismissInterruptions(page);

      await this.randomDelay(
        this.config.queue.minPrePostDelayMs,
        this.config.queue.maxPrePostDelayMs,
      );

      const uploadFrame = await this.getUploadSurface(page);

      await this.captureStep(page, artifacts, "before-upload");

      await this.uploadVideo(uploadFrame, job.input.videoPath);

      await this.waitForUploadReady(page, uploadFrame);

      await this.captureStep(page, artifacts, "after-upload");

      await this.fillCaption(page, uploadFrame, job.input.caption);

      await this.captureStep(page, artifacts, "after-caption");

      await this.randomDelay(
        this.config.queue.minPostActionDelayMs,
        this.config.queue.maxPostActionDelayMs,
      );

      await this.publish(page, uploadFrame);

      await this.captureStep(page, artifacts, "after-publish-click");

      const publishedUrl = await this.waitForPublishSuccess(page, uploadFrame);

      await sleep(account.publish?.post_publish_delay_ms ?? 5_000);

      logger.info(
        {
          jobId: job.jobId,
          accountId: account.account_id,
          publishedUrl,
        },
        "TikTok publish workflow succeeded",
      );

      const successResult: QueueJobResult = {
        success: true,
        message: "TikTok video uploaded and publish action completed.",
        artifacts: [...artifacts.screenshots, ...artifacts.htmlDumps],
      };

      if (publishedUrl !== null) {
        successResult.publishedUrl = publishedUrl;
      }

      return successResult;
    } catch (error) {
      const message =
        error instanceof Error ? error.message : "Unknown TikTok poster error";

      logger.error(
        {
          err: error,
          jobId: job.jobId,
          accountId: account.account_id,
        },
        "TikTok publish workflow failed",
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

  private async getUploadSurface(page: Page): Promise<Page | Frame> {
    if (await this.surfaceHasAnySelector(page, TIKTOK_SELECTORS.fileInputs)) {
      return page;
    }

    for (const frame of page.frames()) {
      if (frame === page.mainFrame() || frame.url() === "about:blank") {
        continue;
      }

      if (
        await this.surfaceHasAnySelector(frame, TIKTOK_SELECTORS.fileInputs)
      ) {
        logger.info({ frameUrl: frame.url() }, "Using upload iframe surface");
        return frame;
      }
    }

    throw new Error(
      "validation_error: unable to locate TikTok upload file input on page or iframe",
    );
  }

  private async surfaceHasAnySelector(
    surface: Page | Frame,
    selectors: readonly string[],
  ): Promise<boolean> {
    for (const selector of selectors) {
      const locator = surface.locator(selector).first();

      try {
        if ((await locator.count()) > 0) {
          return true;
        }
      } catch {
        continue;
      }
    }

    return false;
  }

  private async isSessionExpired(page: Page): Promise<boolean> {
    return this.anySelectorVisible(page, TIKTOK_SELECTORS.loginIndicators);
  }

  private async dismissInterruptions(page: Page): Promise<void> {
    for (const selector of TIKTOK_SELECTORS.modalCloseButtons) {
      const locator = page.locator(selector).first();
      try {
        if ((await locator.count()) > 0 && (await locator.isVisible())) {
          await locator.click({ timeout: 2_000 }).catch(() => undefined);
        }
      } catch {
        continue;
      }
    }

    for (const selector of TIKTOK_SELECTORS.discardDraftButtons) {
      const locator = page.locator(selector).first();
      try {
        if ((await locator.count()) > 0 && (await locator.isVisible())) {
          await locator.click({ timeout: 2_000 }).catch(() => undefined);
        }
      } catch {
        continue;
      }
    }
  }

  private async uploadVideo(
    surface: Page | Frame,
    videoPath: string,
  ): Promise<void> {
    logger.info({ videoPath }, "Uploading TikTok video");

    const input = await this.findFirstExistingLocator(
      surface,
      TIKTOK_SELECTORS.fileInputs,
    );

    await input.setInputFiles(videoPath);
  }

  private async waitForUploadReady(
    page: Page,
    surface: Page | Frame,
  ): Promise<void> {
    const deadline = Date.now() + this.config.browser.uploadTimeoutMs;

    while (Date.now() < deadline) {
      await this.dismissInterruptions(page);

      const uploadStillProcessing = await this.anySelectorVisibleOnSurface(
        surface,
        TIKTOK_SELECTORS.processingIndicators,
      );

      const publishButton = await this.findFirstEnabledLocator(
        surface,
        TIKTOK_SELECTORS.publishButtons,
      ).catch(() => undefined);

      if (!uploadStillProcessing && publishButton) {
        logger.info("Upload appears ready for publish");
        return;
      }

      await sleep(2_000);
    }

    throw new Error(
      "upload_timeout: TikTok upload did not become publish-ready in time",
    );
  }

  private async fillCaption(
    page: Page,
    surface: Page | Frame,
    caption: string,
  ): Promise<void> {
    logger.info(
      {
        captionLength: caption.length,
      },
      "Filling TikTok caption",
    );

    const captionField = await this.findFirstExistingLocator(
      surface,
      TIKTOK_SELECTORS.captionEditors,
    );

    await captionField.click({ timeout: 10_000 });

    const tagName = await captionField
      .evaluate((node) => node.tagName.toLowerCase())
      .catch(() => "div");

    if (tagName === "textarea" || tagName === "input") {
      await captionField.fill("");
      await captionField.fill(caption);
      return;
    }

    await captionField.evaluate((node) => {
      if ("innerText" in node) {
        node.innerText = "";
      }
      if ("textContent" in node) {
        node.textContent = "";
      }
    });

    await page.keyboard.press("Control+A").catch(() => undefined);
    await page.keyboard.press("Meta+A").catch(() => undefined);
    await page.keyboard.press("Backspace").catch(() => undefined);

    await captionField.focus();
    await page.keyboard.insertText(caption);

    const enteredText = await captionField
      .innerText()
      .catch(() => "")
      .then((value) => value.trim());

    if (!enteredText || !enteredText.includes(caption.slice(0, 8))) {
      await captionField.click();
      await page.keyboard.type(caption, { delay: 20 });
    }
  }

  private async publish(page: Page, surface: Page | Frame): Promise<void> {
    await this.dismissInterruptions(page);

    const button = await this.findFirstEnabledLocator(
      surface,
      TIKTOK_SELECTORS.publishButtons,
    );

    await button.scrollIntoViewIfNeeded().catch(() => undefined);
    await button.click({ timeout: 15_000 });

    logger.info("Clicked TikTok publish button");
  }

  private async waitForPublishSuccess(
    page: Page,
    surface: Page | Frame,
  ): Promise<string | null> {
    const initialUrl = page.url();
    const deadline = Date.now() + this.config.browser.publishTimeoutMs;

    while (Date.now() < deadline) {
      await this.dismissInterruptions(page);

      if (
        await this.anySelectorVisible(page, TIKTOK_SELECTORS.successIndicators)
      ) {
        return this.normalizeUrl(page.url(), initialUrl);
      }

      if (
        await this.anySelectorVisibleOnSurface(
          surface,
          TIKTOK_SELECTORS.successIndicators,
        )
      ) {
        return this.normalizeUrl(page.url(), initialUrl);
      }

      const currentUrl = page.url();
      if (
        currentUrl !== initialUrl &&
        !currentUrl.includes("/upload") &&
        !currentUrl.includes("/creator-center/upload")
      ) {
        return currentUrl;
      }

      await sleep(2_000);
    }

    throw new Error(
      "publish_failed: no TikTok publish success signal detected before timeout",
    );
  }

  private normalizeUrl(currentUrl: string, initialUrl: string): string | null {
    if (
      !currentUrl ||
      currentUrl === "about:blank" ||
      currentUrl === initialUrl
    ) {
      return null;
    }

    return currentUrl;
  }

  private async findFirstExistingLocator(
    surface: Page | Frame,
    selectors: readonly string[],
  ): Promise<Locator> {
    for (const selector of selectors) {
      const locator = surface.locator(selector).first();

      try {
        if ((await locator.count()) > 0) {
          return locator;
        }
      } catch {
        continue;
      }
    }

    throw new Error(
      `validation_error: unable to find any matching selector from [${selectors.join(", ")}]`,
    );
  }

  private async findFirstEnabledLocator(
    surface: Page | Frame,
    selectors: readonly string[],
  ): Promise<Locator> {
    for (const selector of selectors) {
      const locator = surface.locator(selector).first();

      try {
        if ((await locator.count()) === 0) {
          continue;
        }

        const visible = await locator.isVisible().catch(() => false);
        if (!visible) {
          continue;
        }

        const disabled = await locator.isDisabled().catch(() => false);
        if (!disabled) {
          return locator;
        }
      } catch {
        continue;
      }
    }

    throw new Error(
      `publish_failed: unable to find an enabled publish button from [${selectors.join(", ")}]`,
    );
  }

  private async anySelectorVisible(
    page: Page,
    selectors: readonly string[],
  ): Promise<boolean> {
    return this.anySelectorVisibleOnSurface(page, selectors);
  }

  private async anySelectorVisibleOnSurface(
    surface: Page | Frame,
    selectors: readonly string[],
  ): Promise<boolean> {
    for (const selector of selectors) {
      const locator = surface.locator(selector).first();

      try {
        const count = await locator.count();
        if (count === 0) {
          continue;
        }

        if (await locator.isVisible().catch(() => false)) {
          return true;
        }
      } catch {
        continue;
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
    if (message.startsWith("upload_timeout")) return "upload_timeout";
    if (message.startsWith("publish_failed")) return "publish_failed";
    return "internal_error";
  }
}
