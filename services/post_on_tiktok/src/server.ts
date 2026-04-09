import express from "express";

import type { AppConfig } from "./config.js";
import type { AccountRegistryService } from "./accounts.js";
import type { TikTokPostQueue } from "./queue.js";
import { buildPostRouter } from "./routes/post.js";
import { logger } from "./logger.js";

export interface ServerDependencies {
  config: AppConfig;
  accountRegistry: AccountRegistryService;
  postQueue: TikTokPostQueue;
}

export interface CreatedServer {
  app: express.Express;
  config: AppConfig["server"];
}

export function createServer(deps: ServerDependencies): CreatedServer {
  const app = express();

  app.disable("x-powered-by");
  app.use(express.json({ limit: "2mb" }));

  app.use((req, res, next) => {
    logger.info(
      {
        method: req.method,
        url: req.originalUrl,
        remoteAddress: req.socket?.remoteAddress,
      },
      "Incoming request",
    );

    res.on("finish", () => {
      if (req.path === "/health") {
        return;
      }

      logger.info(
        {
          method: req.method,
          url: req.originalUrl,
          statusCode: res.statusCode,
        },
        "Request completed",
      );
    });

    next();
  });

  app.use((req, res, next) => {
    const expectedKey = deps.config.security.internalApiKey;

    if (!expectedKey || req.path === "/health") {
      next();
      return;
    }

    const incomingKey = req.header("x-internal-api-key");
    if (incomingKey !== expectedKey) {
      res.status(401).json({
        error: "unauthorized",
        message: "Missing or invalid internal API key.",
      });
      return;
    }

    next();
  });

  app.get("/health", (_req, res) => {
    res.status(200).json({
      status: "ok",
      service: "post_on_tiktok",
      environment: deps.config.server.nodeEnv,
      timestamp: new Date().toISOString(),
    });
  });

  app.get("/accounts", async (_req, res, next) => {
    try {
      const accounts = await deps.accountRegistry.describeAccounts();

      res.status(200).json({
        accounts,
        count: accounts.length,
      });
    } catch (error) {
      next(error);
    }
  });

  app.get("/jobs/:jobId", (req, res) => {
    const job = deps.postQueue.getJob(req.params.jobId);

    if (!job) {
      res.status(404).json({
        error: "job_not_found",
        message: `No job found for id '${req.params.jobId}'.`,
      });
      return;
    }

    res.status(200).json(job);
  });

  app.use(
    "/",
    buildPostRouter({
      config: deps.config,
      accountRegistry: deps.accountRegistry,
      postQueue: deps.postQueue,
    }),
  );

  app.use((req, res) => {
    res.status(404).json({
      error: "not_found",
      message: `Route '${req.method} ${req.path}' does not exist.`,
    });
  });

  app.use(
    (
      error: unknown,
      _req: express.Request,
      res: express.Response,
      _next: express.NextFunction,
    ) => {
      logger.error({ err: error }, "Unhandled server error");

      res.status(500).json({
        error: "internal_error",
        message: "An unexpected server error occurred.",
      });
    },
  );

  return {
    app,
    config: deps.config.server,
  };
}
