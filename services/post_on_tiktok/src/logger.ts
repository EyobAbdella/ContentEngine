import pino from "pino";

const level = process.env.LOG_LEVEL?.trim() || "info";
const nodeEnv = process.env.NODE_ENV?.trim() || "development";

export const logger = pino({
  level,
  base: {
    service: "post_on_tiktok",
    env: nodeEnv,
  },
  timestamp: pino.stdTimeFunctions.isoTime,
});

export type AppLogger = typeof logger;

export type LogContext = Record<string, unknown>;

export function childLogger(bindings: LogContext): AppLogger {
  return logger.child(bindings);
}
