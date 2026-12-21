// Checks GitHub for a newer Heritara release. Runs only when the user selects the version.
// Sends one request to api.github.com; nothing is downloaded, installed or stored.

export const APP_NAME = "Heritara";
export const REPOSITORY = "TariqMK/Heritara";
export const LATEST_URL = `https://api.github.com/repos/${REPOSITORY}/releases/latest`;
export const RELEASES_PAGE = `https://github.com/${REPOSITORY}/releases`;
export const TIMEOUT_MS = 10_000;

/** A failure, with the finished message to show the user. */
export class UpdateError extends Error {}

export type Version = [number, number, number];

export function parseVersion(text: string): Version | null {
  const m = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(text.trim());
  return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
}

export function isBranchBuild(text: string): boolean {
  return /^v?\d+\.\d+\.\d+-[a-z0-9]+(?:-[a-z0-9]+)*\.\d+$/.test(text.trim());
}

export function isNewer(latest: string, current: string): boolean {
  const a = parseVersion(latest);
  const b = parseVersion(current);
  if (!a || !b) return false;
  for (let i = 0; i < 3; i++) {
    if (a[i] !== b[i]) return a[i] > b[i];
  }
  return false;
}

/** Shows a version as "v2.4.0", whatever form it came in. */
export function displayVersion(version: string): string {
  return version.startsWith("v") ? version : `v${version}`;
}

export type UpdateCase = "newer" | "up-to-date" | "dev-build" | "branch-build";

export interface UpdateInfo {
  readonly current: string;
  readonly latest: string;
  readonly url: string;
  readonly notes: string;
  readonly kind: UpdateCase;
}

export function makeInfo(current: string, latest: string, url: string, notes: string): UpdateInfo {
  let kind: UpdateCase;
  if (isBranchBuild(current)) kind = "branch-build";
  else if (!parseVersion(current)) kind = "dev-build";
  else if (isNewer(latest, current)) kind = "newer";
  else kind = "up-to-date";
  return Object.freeze({ current, latest, url, notes, kind });
}

const UNREADABLE = `GitHub sent an answer ${APP_NAME} can't read. Try again later.`;

export function parseRelease(data: unknown, current: string): UpdateInfo {
  if (typeof data !== "object" || data === null || Array.isArray(data)) {
    throw new UpdateError(UNREADABLE);
  }
  const d = data as Record<string, unknown>;
  const tag = d.tag_name;
  if (typeof tag !== "string" || !parseVersion(tag)) throw new UpdateError(UNREADABLE);
  const url =
    typeof d.html_url === "string" && d.html_url.startsWith("https://")
      ? d.html_url
      : RELEASES_PAGE;
  const notes = typeof d.body === "string" ? d.body.trim() : "";
  return makeInfo(current, tag, url, notes);
}

type Fetch = typeof fetch;

/** Asks GitHub for the latest release. `fetchFn` is replaced in tests. */
export async function check(current: string, fetchFn: Fetch = fetch): Promise<UpdateInfo> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), TIMEOUT_MS);
  let response: Response;
  try {
    // The webview sends its own User-Agent; browsers don't let a page replace it.
    response = await fetchFn(LATEST_URL, {
      headers: { Accept: "application/vnd.github+json" },
      signal: controller.signal,
      cache: "no-store",
    });
  } catch (e) {
    if (e instanceof DOMException && e.name === "AbortError") {
      throw new UpdateError(
        "Can't reach GitHub: no answer after 10 seconds. Check the internet connection.",
      );
    }
    // fetch doesn't say why it failed, so the advice also covers a rejected security certificate.
    const reason = e instanceof Error ? e.message : String(e);
    throw new UpdateError(
      `Can't reach GitHub: ${reason}. Check the internet connection, the computer's date and time, and any antivirus or VPN that inspects web traffic.`,
    );
  } finally {
    clearTimeout(timer);
  }
  if (response.status === 404) throw new UpdateError(`No ${APP_NAME} releases are published yet.`);
  if (response.status === 403 || response.status === 429) {
    throw new UpdateError("GitHub limits how often it can be checked. Try again in an hour.");
  }
  if (!response.ok) {
    throw new UpdateError(`GitHub answered with error ${response.status}. Try again later.`);
  }
  let data: unknown;
  try {
    data = await response.json();
  } catch {
    throw new UpdateError(UNREADABLE);
  }
  return parseRelease(data, current);
}

/** The headline and detail text for the result dialog. */
export function summary(info: UpdateInfo): { headline: string; detail: string } {
  const current = displayVersion(info.current);
  const latest = displayVersion(info.latest);
  switch (info.kind) {
    case "newer":
      return {
        headline: `${APP_NAME} ${latest} is available.`,
        detail: `You have ${current}. Open the release page to download the new version.`,
      };
    case "dev-build":
      return {
        headline: "This is a development build.",
        detail: `You are running ${current}. The latest release is ${latest}.`,
      };
    case "branch-build":
      return {
        headline: "This is a test build.",
        detail: `You are running ${current}. The latest release is ${latest}.`,
      };
    default:
      return {
        headline: `${APP_NAME} is up to date.`,
        detail: `${current} is the latest release.`,
      };
  }
}

/** True when the dialog offers the Open release page button. */
export function offersReleasePage(info: UpdateInfo): boolean {
  return info.kind !== "up-to-date";
}
