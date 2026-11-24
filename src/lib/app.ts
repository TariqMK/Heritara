// Talks to Heritara's Rust side: app details, the log file, and opening links or folders.

import { invoke } from "@tauri-apps/api/core";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";

export interface AppInfo {
  name: string;
  version: string;
  buildKind: "release" | "branch" | "development";
  os: string;
  platform: "macos" | "windows" | "linux";
  dataDir: string;
  logFile: string;
  dataDirError: string | null;
}

export function getAppInfo(): Promise<AppInfo> {
  return invoke<AppInfo>("app_info");
}

type Level = "info" | "warning" | "error";

/** Writes one line to Heritara.log. Never throws: logging must not break the app. */
export function log(level: Level, area: string, message: string): void {
  invoke("log_from_ui", { level, area, message }).catch(() => {});
}

/** Sends errors from the window to the log file, with their stack traces. */
export function installErrorLogging(): void {
  window.addEventListener("error", (event) => {
    const stack = event.error instanceof Error ? `\n${event.error.stack ?? ""}` : "";
    log("error", "error", `Unhandled error: ${event.message}${stack}`);
  });
  window.addEventListener("unhandledrejection", (event) => {
    const r = event.reason;
    const text = r instanceof Error ? `${r.message}\n${r.stack ?? ""}` : String(r);
    log("error", "error", `Unhandled promise rejection: ${text}`);
  });
}

/** The file manager's name on this platform, for the View Logs tooltip. */
export function fileManagerName(platform: AppInfo["platform"]): string {
  if (platform === "macos") return "Finder";
  if (platform === "windows") return "File Explorer";
  return "the file manager";
}

/** Shows Heritara.log in the file manager. Throws if it can't. */
export async function revealLogFile(info: AppInfo): Promise<void> {
  await invoke("flush_log");
  await revealItemInDir(info.logFile);
}

/** Opens an https link in the default browser. */
export async function openInBrowser(url: string): Promise<void> {
  if (!url.startsWith("https://")) throw new Error(`Refused to open a non-https link: ${url}`);
  await openUrl(url);
}
