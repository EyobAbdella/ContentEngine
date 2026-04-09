import fs from "node:fs/promises";
import path from "node:path";
import { chromium } from "playwright";

import { getConfig } from "./config.js";
import { AccountRegistryService } from "./accounts.js";
import { logger } from "./logger.js";

type CliArgs = {
  accountId: string;
  openUrl?: string;
};

function printUsage(): void {
  console.log(
    `
Usage:
  pnpm --dir services/post_on_tiktok exec tsx src/bootstrap_profile.ts <account_id> [url]
  pnpm --dir services/post_on_tiktok run bootstrap:profile -- <account_id>
  pnpm --dir services/post_on_tiktok run bootstrap:profile -- <account_id> https://www.tiktok.com/login

Examples:
  pnpm --dir services/post_on_tiktok run bootstrap:profile -- account_a
  pnpm --dir services/post_on_tiktok run bootstrap:profile -- account_b https://www.tiktok.com/login
`.trim(),
  );
}

function parseArgs(argv: string[]): CliArgs {
  const positional = argv.filter((arg) => !arg.startsWith("--"));

  if (
    positional.length === 0 ||
    positional.includes("-h") ||
    positional.includes("--help")
  ) {
    printUsage();
    process.exit(positional.length === 0 ? 1 : 0);
  }

  const accountId = positional[0];
  const openUrl = positional[1];

  if (!accountId) {
    printUsage();
    throw new Error("Missing required account_id argument.");
  }

  if (openUrl !== undefined) {
    return {
      accountId,
      openUrl,
    };
  }

  return {
    accountId,
  };
}

async function ensureDirectoryExists(dirPath: string): Promise<void> {
  await fs.mkdir(dirPath, { recursive: true });
}

async function bootstrapProfile(args: CliArgs): Promise<void> {
  const config = getConfig();

  await ensureDirectoryExists(config.paths.profilesRoot);
  await ensureDirectoryExists(config.paths.logDir);

  const accountRegistry = new AccountRegistryService(config);
  await accountRegistry.load();

  const account = await accountRegistry.getAccountById(args.accountId);

  await ensureDirectoryExists(account.profile_path);

  const targetUrl = args.openUrl?.trim() || `${config.tiktok.baseUrl}/login`;

  logger.info(
    {
      accountId: account.account_id,
      profilePath: account.profile_path,
      targetUrl,
    },
    "Launching bootstrap profile for manual TikTok login",
  );

  const context = await chromium.launchPersistentContext(account.profile_path, {
    channel: "chrome",
    headless: false,
    slowMo: Math.max(config.browser.slowMoMs, 100),
    viewport: null,
    args: ["--start-maximized"],
  });

  context.setDefaultNavigationTimeout(config.browser.navigationTimeoutMs);
  context.setDefaultTimeout(config.browser.actionTimeoutMs);

  const page = context.pages()[0] ?? (await context.newPage());

  try {
    await page.goto(targetUrl, {
      waitUntil: "domcontentloaded",
      timeout: config.browser.navigationTimeoutMs,
    });

    console.log("");
    console.log("TikTok profile bootstrap browser is now open.");
    console.log("");
    console.log(`Account ID:    ${account.account_id}`);
    console.log(`Display Name:  ${account.display_name}`);
    console.log(`Profile Path:  ${account.profile_path}`);
    console.log(`Opened URL:    ${targetUrl}`);
    console.log("");
    console.log("Next steps:");
    console.log("1. Log into TikTok manually in the opened browser window.");
    console.log(
      "2. Complete any 2FA, email, phone, or captcha steps if prompted.",
    );
    console.log("3. Confirm you can access the account normally.");
    console.log("4. When you are done, return here and press ENTER.");
    console.log("");
    console.log(
      "After you press ENTER, the browser will close and the session will remain saved in this profile.",
    );
    console.log("");

    await new Promise<void>((resolve) => {
      process.stdin.resume();
      process.stdin.setEncoding("utf8");
      process.stdout.write(
        "Press ENTER after login is complete to close the browser and save the session... ",
      );
      process.stdin.once("data", () => {
        resolve();
      });
    });

    logger.info(
      {
        accountId: account.account_id,
        profilePath: account.profile_path,
      },
      "Manual TikTok login bootstrap completed",
    );

    console.log("");
    console.log("Profile bootstrap complete.");
    console.log(`Saved session profile: ${account.profile_path}`);
    console.log("You can now reuse this profile for automated posting.");
  } finally {
    await context.close().catch((error: unknown) => {
      logger.warn(
        {
          err: error,
          accountId: account.account_id,
        },
        "Failed to close bootstrap browser context cleanly",
      );
    });
  }
}

async function main(): Promise<void> {
  const args = parseArgs(process.argv.slice(2));
  await bootstrapProfile(args);
}

main().catch((error: unknown) => {
  logger.error({ err: error }, "Failed to bootstrap TikTok profile");

  const message =
    error instanceof Error ? error.message : "Unknown bootstrap error";

  console.error("");
  console.error(`Bootstrap failed: ${message}`);
  console.error("");
  printUsage();

  process.exit(1);
});
