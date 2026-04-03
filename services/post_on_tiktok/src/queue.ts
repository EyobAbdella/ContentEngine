import { randomUUID } from "node:crypto";

export type QueueJobStatus =
  | "queued"
  | "running"
  | "succeeded"
  | "failed"
  | "cancelled";

export interface QueueJobInput {
  accountId: string;
  videoPath: string;
  caption: string;
}

export interface QueueJobResult {
  success: boolean;
  message: string;
  publishedUrl?: string;
  errorCode?: string;
  artifacts?: string[];
}

export interface QueueJobRecord {
  jobId: string;
  input: QueueJobInput;
  status: QueueJobStatus;
  createdAt: string;
  startedAt?: string;
  finishedAt?: string;
  result?: QueueJobResult;
  attempts: number;
}

export interface QueueExecutionContext {
  wait: (ms: number) => Promise<void>;
}

export type QueueWorker = (
  job: QueueJobRecord,
  context: QueueExecutionContext,
) => Promise<QueueJobResult>;

export interface QueueOptions {
  minDelayBetweenJobsMs?: number;
  maxHistory?: number;
}

function nowIso(): string {
  return new Date().toISOString();
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

export class TikTokPostQueue {
  private readonly pending: QueueJobRecord[] = [];
  private readonly jobs = new Map<string, QueueJobRecord>();
  private readonly history: string[] = [];
  private readonly worker: QueueWorker;
  private readonly minDelayBetweenJobsMs: number;
  private readonly maxHistory: number;

  private processing = false;
  private lastFinishedAtMs = 0;

  constructor(worker: QueueWorker, options: QueueOptions = {}) {
    this.worker = worker;
    this.minDelayBetweenJobsMs = options.minDelayBetweenJobsMs ?? 0;
    this.maxHistory = options.maxHistory ?? 500;
  }

  enqueue(input: QueueJobInput): QueueJobRecord {
    const job: QueueJobRecord = {
      jobId: randomUUID(),
      input,
      status: "queued",
      createdAt: nowIso(),
      attempts: 0,
    };

    this.pending.push(job);
    this.jobs.set(job.jobId, job);
    this.startProcessing().catch(() => {
      // The per-job error handling in processNext() updates job state.
      // This catch only prevents an unhandled promise rejection.
    });

    return this.cloneJob(job);
  }

  getJob(jobId: string): QueueJobRecord | undefined {
    const job = this.jobs.get(jobId);
    return job ? this.cloneJob(job) : undefined;
  }

  listJobs(): QueueJobRecord[] {
    return Array.from(this.jobs.values())
      .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
      .map((job) => this.cloneJob(job));
  }

  getPendingCount(): number {
    return this.pending.length;
  }

  isProcessing(): boolean {
    return this.processing;
  }

  async drain(): Promise<void> {
    while (this.processing || this.pending.length > 0) {
      await sleep(50);
    }
  }

  cancelQueuedJob(jobId: string): boolean {
    const index = this.pending.findIndex((job) => job.jobId === jobId);
    if (index === -1) {
      return false;
    }

    const [job] = this.pending.splice(index, 1);
    if (!job) {
      return false;
    }

    job.status = "cancelled";
    job.finishedAt = nowIso();
    job.result = {
      success: false,
      message: "Job was cancelled before execution",
      errorCode: "job_cancelled",
    };

    this.recordHistory(job.jobId);
    return true;
  }

  private async startProcessing(): Promise<void> {
    if (this.processing) {
      return;
    }

    this.processing = true;

    try {
      while (this.pending.length > 0) {
        await this.processNext();
      }
    } finally {
      this.processing = false;
    }
  }

  private async processNext(): Promise<void> {
    const nextJob = this.pending.shift();
    if (!nextJob) {
      return;
    }

    const now = Date.now();
    const msSinceLastFinish = now - this.lastFinishedAtMs;
    const requiredDelay = Math.max(
      0,
      this.minDelayBetweenJobsMs - msSinceLastFinish,
    );

    if (requiredDelay > 0) {
      await sleep(requiredDelay);
    }

    nextJob.status = "running";
    nextJob.startedAt = nowIso();
    nextJob.attempts += 1;

    try {
      const result = await this.worker(nextJob, { wait: sleep });

      nextJob.status = result.success ? "succeeded" : "failed";
      nextJob.result = result;
      nextJob.finishedAt = nowIso();
    } catch (error) {
      const message =
        error instanceof Error ? error.message : "Unknown queue worker error";

      nextJob.status = "failed";
      nextJob.finishedAt = nowIso();
      nextJob.result = {
        success: false,
        message,
        errorCode: "queue_worker_error",
      };
    } finally {
      this.lastFinishedAtMs = Date.now();
      this.recordHistory(nextJob.jobId);
      this.pruneHistory();
    }
  }

  private recordHistory(jobId: string): void {
    this.history.push(jobId);
  }

  private pruneHistory(): void {
    while (this.history.length > this.maxHistory) {
      const oldestJobId = this.history.shift();
      if (!oldestJobId) {
        continue;
      }

      const job = this.jobs.get(oldestJobId);
      if (!job) {
        continue;
      }

      if (job.status === "running" || job.status === "queued") {
        continue;
      }

      this.jobs.delete(oldestJobId);
    }
  }

  private cloneJob(job: QueueJobRecord): QueueJobRecord {
    const cloned: QueueJobRecord = {
      ...job,
      input: { ...job.input },
      attempts: job.attempts,
      status: job.status,
      createdAt: job.createdAt,
    };

    if (job.startedAt !== undefined) {
      cloned.startedAt = job.startedAt;
    }

    if (job.finishedAt !== undefined) {
      cloned.finishedAt = job.finishedAt;
    }

    if (job.result !== undefined) {
      const result: QueueJobResult = {
        success: job.result.success,
        message: job.result.message,
      };

      if (job.result.publishedUrl !== undefined) {
        result.publishedUrl = job.result.publishedUrl;
      }

      if (job.result.errorCode !== undefined) {
        result.errorCode = job.result.errorCode;
      }

      if (job.result.artifacts !== undefined) {
        result.artifacts = [...job.result.artifacts];
      }

      cloned.result = result;
    }

    return cloned;
  }
}
