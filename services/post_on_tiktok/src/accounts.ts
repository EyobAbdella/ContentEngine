import path from "node:path";
import fs from "node:fs/promises";
import { z } from "zod";
import type { AppConfig } from "./config.js";

const AccountPublishConfigSchema = z
  .object({
    headless: z.boolean().optional(),
    pre_publish_delay_ms: z.number().int().nonnegative().optional(),
    post_publish_delay_ms: z.number().int().nonnegative().optional(),
  })
  .strict();

const AccountSchema = z
  .object({
    account_id: z.string().min(1),
    display_name: z.string().min(1),
    profile_path: z.string().min(1),
    enabled: z.boolean(),
    cooldown_seconds: z.number().int().nonnegative().optional(),
    notes: z.string().optional(),
    tags: z.array(z.string()).default([]),
    publish: AccountPublishConfigSchema.optional(),
  })
  .strict();

const RegistryDefaultsSchema = z
  .object({
    max_concurrent_posts: z.number().int().positive().optional(),
    min_delay_between_posts_ms: z.number().int().nonnegative().optional(),
    max_delay_between_posts_ms: z.number().int().nonnegative().optional(),
    job_timeout_ms: z.number().int().positive().optional(),
    navigation_timeout_ms: z.number().int().positive().optional(),
    upload_timeout_ms: z.number().int().positive().optional(),
    artifacts_dir: z.string().min(1).optional(),
    screenshots_on_failure: z.boolean().optional(),
  })
  .strict()
  .default({});

const AccountRegistryFileSchema = z
  .object({
    accounts: z.array(AccountSchema),
    defaults: RegistryDefaultsSchema.optional(),
  })
  .strict();

export type AccountPublishConfig = z.infer<typeof AccountPublishConfigSchema>;
export type AccountRegistryDefaults = z.infer<typeof RegistryDefaultsSchema>;
export type RawAccountConfig = z.infer<typeof AccountSchema>;

export interface TikTokAccount {
  account_id: string;
  display_name: string;
  profile_path: string;
  enabled: boolean;
  cooldown_seconds?: number;
  notes?: string;
  tags: string[];
  publish?: AccountPublishConfig;
}

export interface AccountSummary {
  account_id: string;
  display_name: string;
  enabled: boolean;
  profile_path: string;
  profile_exists: boolean;
  cooldown_seconds?: number;
  notes?: string;
  tags: string[];
}

export interface AccountRegistry {
  accounts: TikTokAccount[];
  defaults: AccountRegistryDefaults;
}

export class AccountRegistryError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "AccountRegistryError";
  }
}

export class AccountRegistryService {
  private registry: AccountRegistry | null = null;

  constructor(private readonly config: AppConfig) {}

  async load(): Promise<AccountRegistry> {
    const raw = await fs.readFile(this.config.paths.accountsConfigPath, "utf8");
    const parsedJson = JSON.parse(raw) as unknown;
    const parsed = AccountRegistryFileSchema.parse(parsedJson);

    const seenAccountIds = new Set<string>();

    const accounts: TikTokAccount[] = parsed.accounts.map((account) => {
      if (seenAccountIds.has(account.account_id)) {
        throw new AccountRegistryError(
          `Duplicate account_id found in account registry: ${account.account_id}`,
        );
      }

      seenAccountIds.add(account.account_id);

      const resolvedAccount: TikTokAccount = {
        account_id: account.account_id,
        display_name: account.display_name,
        profile_path: this.resolveProfilePath(account.profile_path),
        enabled: account.enabled,
        tags: account.tags,
      };

      if (account.cooldown_seconds !== undefined) {
        resolvedAccount.cooldown_seconds = account.cooldown_seconds;
      }

      if (account.notes !== undefined) {
        resolvedAccount.notes = account.notes;
      }

      if (account.publish !== undefined) {
        resolvedAccount.publish = account.publish;
      }

      return resolvedAccount;
    });

    this.registry = {
      accounts,
      defaults: parsed.defaults ?? {},
    };

    return this.registry;
  }

  async reload(): Promise<AccountRegistry> {
    this.registry = null;
    return this.load();
  }

  async getRegistry(): Promise<AccountRegistry> {
    if (this.registry) {
      return this.registry;
    }

    return this.load();
  }

  async listAccounts(): Promise<TikTokAccount[]> {
    const registry = await this.getRegistry();
    return [...registry.accounts];
  }

  async getAccountById(accountId: string): Promise<TikTokAccount> {
    const registry = await this.getRegistry();
    const account = registry.accounts.find(
      (candidate) => candidate.account_id === accountId,
    );

    if (!account) {
      throw new AccountRegistryError(`TikTok account not found: ${accountId}`);
    }

    return account;
  }

  async getEnabledAccountById(accountId: string): Promise<TikTokAccount> {
    const account = await this.getAccountById(accountId);

    if (!account.enabled) {
      throw new AccountRegistryError(
        `TikTok account is disabled: ${accountId}`,
      );
    }

    return account;
  }

  async accountExists(accountId: string): Promise<boolean> {
    const registry = await this.getRegistry();
    return registry.accounts.some(
      (candidate) => candidate.account_id === accountId,
    );
  }

  async profileExists(accountId: string): Promise<boolean> {
    const account = await this.getAccountById(accountId);
    return this.safeProfileExists(account.profile_path);
  }

  async describeAccounts(): Promise<AccountSummary[]> {
    const accounts = await this.listAccounts();

    return Promise.all(
      accounts.map(async (account) => {
        const summary: AccountSummary = {
          account_id: account.account_id,
          display_name: account.display_name,
          enabled: account.enabled,
          profile_path: account.profile_path,
          profile_exists: await this.safeProfileExists(account.profile_path),
          tags: account.tags,
        };

        if (account.cooldown_seconds !== undefined) {
          summary.cooldown_seconds = account.cooldown_seconds;
        }

        if (account.notes !== undefined) {
          summary.notes = account.notes;
        }

        return summary;
      }),
    );
  }

  private resolveProfilePath(profilePath: string): string {
    if (path.isAbsolute(profilePath)) {
      return profilePath;
    }

    const configDir = path.dirname(this.config.paths.accountsConfigPath);
    return path.resolve(configDir, profilePath);
  }

  private async safeProfileExists(profilePath: string): Promise<boolean> {
    try {
      const stats = await fs.stat(profilePath);
      return stats.isDirectory();
    } catch {
      return false;
    }
  }
}
