import { Router, type Request, type Response } from "express";
import { z } from "zod";

import type { AccountRegistryService } from "../accounts.js";
import type { AppConfig } from "../config.js";
import type {
  QueueJobInput,
  QueueJobRecord,
  TikTokPostQueue,
} from "../queue.js";

const postRequestSchema = z.object({
  video_path: z.string().min(1, "video_path is required"),
  caption: z
    .string()
    .min(1, "caption is required")
    .max(2200, "caption must be 2200 characters or fewer"),
  account_id: z.string().min(1, "account_id is required"),
});

interface PostRouterDependencies {
  config: AppConfig;
  accountRegistry: AccountRegistryService;
  postQueue: TikTokPostQueue;
}

function toAcceptedResponse(job: QueueJobRecord) {
  return {
    job_id: job.jobId,
    status: job.status,
    account_id: job.input.accountId,
    video_path: job.input.videoPath,
    caption: job.input.caption,
    requested_at: job.createdAt,
    message: "Post request accepted",
  };
}

function toJobResponse(job: QueueJobRecord) {
  return {
    job_id: job.jobId,
    status: job.status,
    requested_at: job.createdAt,
    started_at: job.startedAt ?? null,
    finished_at: job.finishedAt ?? null,
    attempts: job.attempts,
    account_id: job.input.accountId,
    video_path: job.input.videoPath,
    caption: job.input.caption,
    result: job.result
      ? {
          success: job.result.success,
          message: job.result.message,
          published_url: job.result.publishedUrl ?? null,
          error_code: job.result.errorCode ?? null,
          artifacts: job.result.artifacts ?? [],
        }
      : null,
  };
}

export function buildPostRouter(deps: PostRouterDependencies): Router {
  const router = Router();

  router.post("/post", async (req: Request, res: Response) => {
    const parsed = postRequestSchema.safeParse(req.body);

    if (!parsed.success) {
      return res.status(400).json({
        error: "validation_error",
        message: "Invalid post request payload.",
        details: parsed.error.flatten(),
      });
    }

    const payload = parsed.data;

    try {
      const account = await deps.accountRegistry.getEnabledAccountById(
        payload.account_id,
      );

      const queueInput: QueueJobInput = {
        accountId: account.account_id,
        videoPath: payload.video_path,
        caption: payload.caption,
      };

      const job = deps.postQueue.enqueue(queueInput);

      return res.status(202).json(toAcceptedResponse(job));
    } catch (error) {
      const message =
        error instanceof Error
          ? error.message
          : "Unknown account resolution error";

      const normalizedMessage = message.toLowerCase();

      if (normalizedMessage.includes("not found")) {
        return res.status(404).json({
          error: "account_not_found",
          message,
        });
      }

      if (normalizedMessage.includes("disabled")) {
        return res.status(409).json({
          error: "account_disabled",
          message,
        });
      }

      return res.status(500).json({
        error: "internal_error",
        message,
      });
    }
  });

  router.get("/jobs/:jobId", (req: Request, res: Response) => {
    const rawJobId = req.params.jobId;
    const jobId = typeof rawJobId === "string" ? rawJobId : rawJobId?.[0];

    if (!jobId) {
      return res.status(400).json({
        error: "validation_error",
        message: "Missing job id.",
      });
    }

    const job = deps.postQueue.getJob(jobId);

    if (!job) {
      return res.status(404).json({
        error: "job_not_found",
        message: `No job exists for job_id '${jobId}'.`,
      });
    }

    return res.status(200).json(toJobResponse(job));
  });

  router.get("/jobs", (_req: Request, res: Response) => {
    const jobs = deps.postQueue.listJobs().map(toJobResponse);

    return res.status(200).json({
      jobs,
      count: jobs.length,
    });
  });

  router.get("/accounts", async (_req: Request, res: Response) => {
    try {
      const accounts = await deps.accountRegistry.describeAccounts();

      return res.status(200).json({
        accounts,
        count: accounts.length,
      });
    } catch (error) {
      const message =
        error instanceof Error
          ? error.message
          : "Failed to load account registry";

      return res.status(500).json({
        error: "internal_error",
        message,
      });
    }
  });

  router.get("/health", (_req: Request, res: Response) => {
    return res.status(200).json({
      status: "ok",
      service: "post_on_tiktok",
      environment: deps.config.server.nodeEnv,
      timestamp: new Date().toISOString(),
    });
  });

  return router;
}
