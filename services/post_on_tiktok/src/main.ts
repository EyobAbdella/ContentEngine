import fs from "node:fs/promises";

import { getConfig } from "./config.js";
import { logger } from "./logger.js";
import { AccountRegistryService } from "./accounts.js";
import { TikTokPostQueue } from "./queue.js";
import { TikTokPoster } from "./playwright/poster.js";
import { createServer } from "./server.js";

async function ensureRuntimeDirectories(
  config: ReturnType<typeof getConfig>,
): Promise<void> {
  await fs.mkdir(config.paths.logDir, { recursive: true });
  await fs.mkdir(config.paths.profilesRoot, { recursive: true });
}

async function main(): Promise<void> {
  const config = getConfig();

  await ensureRuntimeDirectories(config);

  const accountRegistry = new AccountRegistryService(config);
  await accountRegistry.load();

  const poster = new TikTokPoster(config);

  const postQueue = new TikTokPostQueue(
    async (job) => {
      const account = await accountRegistry.getEnabledAccountById(
        job.input.accountId,
      );
      return poster.run(job, account);
    },
    {
      minDelayBetweenJobsMs: config.queue.minPrePostDelayMs,
      maxHistory: 500,
    },
  );

  const server = createServer({
    config,
    accountRegistry,
    postQueue,
  });

  const httpServer = server.app.listen(
    server.config.port,
    server.config.host,
    () => {
      logger.info(
        {
          service: "post_on_tiktok",
          host: server.config.host,
          port: server.config.port,
          environment: server.config.nodeEnv,
          accountsConfigPath: config.paths.accountsConfigPath,
          profilesRoot: config.paths.profilesRoot,
          logDir: config.paths.logDir,
        },
        "TikTok poster service started",
      );
    },
  );

  const shutdown = async (signal: NodeJS.Signals): Promise<void> => {
    logger.info({ signal }, "Shutdown signal received");

    await new Promise<void>((resolve, reject) => {
      httpServer.close((error?: Error) => {
        if (error) {
          reject(error);
          return;
        }

        resolve();
      });
    });

    logger.info("TikTok poster service stopped");
    process.exit(0);
  };

  process.on("SIGINT", () => {
    void shutdown("SIGINT");
  });

  process.on("SIGTERM", () => {
    void shutdown("SIGTERM");
  });
}

main().catch((error: unknown) => {
  logger.error({ error }, "Failed to start TikTok poster service");
  process.exit(1);
});
