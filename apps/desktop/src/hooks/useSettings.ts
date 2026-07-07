import { useQuery, useMutation, useQueryClient } from "@tanstack/react-query";
import {
  getSetting,
  setSetting,
  pruneCostRecords,
  testAiConnection,
  getProxyAuthToken,
  getProxyStatus,
  getCurrentAppVersion,
  checkAppUpdate,
  installAppUpdate,
  skipUpdateVersion,
  checkGhInstalled,
  checkGhAuthenticated,
  getProjectList,
  getScanConfig,
  setScanInterval,
  setExceptionCollectorEnabled,
  triggerExceptionScan,
} from "../invoke";
import type { UpdateCheckResult, ProjectInfo } from "../invoke";
import { queryKeys } from "./queryKeys";

/** Settings data shape loaded from the backend. */
export interface Settings {
  aiSummaryModel: string;
  aiMaxTokens: string;
  aiAutoSummary: boolean;
  aiSummaryLang: string;
  dataRetentionDays: number;
  appTheme: "dark" | "light";
  appLanguage: "zh" | "en";
  appExchangeRate: string;
}

/** Fetch all app settings in a single query. */
export function useSettings() {
  return useQuery<Settings>({
    queryKey: queryKeys.settings.all,
    queryFn: async () => {
      const [mdl, tok, autoS, lang, ret, savedTheme, savedLang, savedRate] =
        await Promise.all([
          getSetting("ai.summary_model"),
          getSetting("ai.max_tokens"),
          getSetting("ai.auto_summary"),
          getSetting("ai.summary_lang"),
          getSetting("data.retention_days"),
          getSetting("app.theme"),
          getSetting("app.language"),
          getSetting("app.exchange_rate"),
        ]);
      return {
        aiSummaryModel: mdl ?? "deepseek-v4-flash",
        aiMaxTokens: tok ?? "100",
        aiAutoSummary: autoS === "true",
        aiSummaryLang: lang ?? "zh",
        dataRetentionDays: ret ? Number(ret) : 90,
        appTheme:
          savedTheme === "light" ? "light" : "dark",
        appLanguage:
          savedLang === "zh" || savedLang === "en"
            ? (savedLang as "zh" | "en")
            : "zh",
        appExchangeRate: savedRate ?? "7.25",
      };
    },
  });
}

/** Mutation to persist one or more settings. */
export function useSetSettings() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: async (s: Partial<Settings>) => {
      const ps: Promise<unknown>[] = [];
      if (s.aiSummaryModel !== undefined)
        ps.push(setSetting("ai.summary_model", s.aiSummaryModel));
      if (s.aiMaxTokens !== undefined)
        ps.push(setSetting("ai.max_tokens", s.aiMaxTokens));
      if (s.aiAutoSummary !== undefined)
        ps.push(
          setSetting("ai.auto_summary", s.aiAutoSummary ? "true" : "false"),
        );
      if (s.aiSummaryLang !== undefined)
        ps.push(setSetting("ai.summary_lang", s.aiSummaryLang));
      if (s.dataRetentionDays !== undefined)
        ps.push(
          setSetting("data.retention_days", String(s.dataRetentionDays)),
        );
      if (s.appTheme !== undefined)
        ps.push(setSetting("app.theme", s.appTheme));
      if (s.appLanguage !== undefined)
        ps.push(setSetting("app.language", s.appLanguage));
      if (s.appExchangeRate !== undefined)
        ps.push(setSetting("app.exchange_rate", s.appExchangeRate));
      await Promise.all(ps);
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: queryKeys.settings.all });
    },
  });
}

/** Fetch the proxy auth token. */
export function useProxyAuthToken() {
  return useQuery<string>({
    queryKey: queryKeys.proxy.authToken,
    queryFn: getProxyAuthToken,
  });
}

/** Fetch the proxy status. */
export function useProxyStatus() {
  return useQuery({
    queryKey: queryKeys.proxy.status,
    queryFn: getProxyStatus,
  });
}

/** Fetch the current app version. */
export function useAppVersion() {
  return useQuery<string>({
    queryKey: queryKeys.app.version,
    queryFn: getCurrentAppVersion,
  });
}

/** Mutation to test the AI connection. */
export function useTestAiConnection() {
  return useMutation({
    mutationFn: (args: { proxyPort: number; model: string }) =>
      testAiConnection(
        `http://127.0.0.1:${args.proxyPort}`,
        "token-fleet-switch-dev-key",
        args.model,
      ),
  });
}

/** Mutation to prune cost records older than N days. */
export function usePruneCostRecords() {
  return useMutation({
    mutationFn: pruneCostRecords,
  });
}

/** Mutation to check for app updates. */
export function useCheckAppUpdate() {
  return useMutation<UpdateCheckResult>({
    mutationFn: checkAppUpdate,
  });
}

/** Mutation to install an app update. */
export function useInstallAppUpdate() {
  return useMutation({
    mutationFn: installAppUpdate,
  });
}

/** Mutation to skip a specific update version. */
export function useSkipUpdateVersion() {
  return useMutation({
    mutationFn: skipUpdateVersion,
  });
}

// ── Exception Collector hooks ──────────────────────────────────────────

/** Check whether the `gh` CLI is installed. */
export function useGhInstalled() {
  return useQuery<boolean>({
    queryKey: queryKeys.exceptionCollector.ghInstalled,
    queryFn: checkGhInstalled,
  });
}

/** Query for gh CLI authenticated status (not cached — refetch on demand). */
export function useGhAuthenticated() {
  return useMutation({
    mutationFn: checkGhAuthenticated,
  });
}

/** Get the exception collector project list. */
export function useProjectList() {
  return useQuery<ProjectInfo[]>({
    queryKey: queryKeys.exceptionCollector.projects,
    queryFn: getProjectList,
  });
}

/** Get the scan config (interval + enabled). */
export function useScanConfig() {
  return useQuery({
    queryKey: queryKeys.exceptionCollector.scanConfig,
    queryFn: getScanConfig,
  });
}

/** Mutation to set scan interval. Invalidates scan config on success. */
export function useSetScanInterval() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: setScanInterval,
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.exceptionCollector.scanConfig,
      });
    },
  });
}

/** Mutation to toggle exception collector enabled state. */
export function useSetExceptionCollectorEnabled() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: setExceptionCollectorEnabled,
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.exceptionCollector.scanConfig,
      });
    },
  });
}

/** Mutation to trigger an exception scan. Invalidates project list on success. */
export function useTriggerExceptionScan() {
  const qc = useQueryClient();
  return useMutation<string>({
    mutationFn: triggerExceptionScan,
    onSuccess: () => {
      void qc.invalidateQueries({
        queryKey: queryKeys.exceptionCollector.projects,
      });
    },
  });
}
