// Tests the update check without a network: parsing, comparison, responses and error messages.

import { describe, expect, it } from "vitest";
import {
  RELEASES_PAGE,
  UpdateError,
  check,
  isNewer,
  makeInfo,
  offersReleasePage,
  parseRelease,
  parseVersion,
  summary,
} from "./update-check";

const release = {
  tag_name: "v2.5.0",
  html_url: "https://github.com/TariqMK/Heritara/releases/tag/v2.5.0",
  body: "  Notes  ",
};

function stubFetch(status: number, body: unknown, raw = false): typeof fetch {
  return (async () =>
    new Response(raw ? (body as string) : JSON.stringify(body), { status })) as typeof fetch;
}

async function errorOf(p: Promise<unknown>): Promise<string> {
  try {
    await p;
  } catch (e) {
    expect(e).toBeInstanceOf(UpdateError);
    return (e as Error).message;
  }
  throw new Error("expected an UpdateError");
}

describe("versions", () => {
  it("parses with or without v", () => {
    expect(parseVersion("v1.2.3")).toEqual([1, 2, 3]);
    expect(parseVersion(" 1.2.3 ")).toEqual([1, 2, 3]);
    expect(parseVersion("0.0.0-dev")).toBeNull();
    expect(parseVersion("v1.5.0-new-sync.1")).toBeNull();
  });

  it("compares as numbers", () => {
    expect(isNewer("0.10.0", "0.9.0")).toBe(true);
    expect(isNewer("v1.0.0", "1.0.0")).toBe(false);
    expect(isNewer("v1.0.0", "0.0.0-dev")).toBe(false);
  });

  it("works out each case", () => {
    expect(makeInfo("2.4.0", "v2.5.0", "", "").kind).toBe("newer");
    expect(makeInfo("2.5.0", "v2.5.0", "", "").kind).toBe("up-to-date");
    expect(makeInfo("2.6.0", "v2.5.0", "", "").kind).toBe("up-to-date");
    expect(makeInfo("0.0.0-dev", "v2.5.0", "", "").kind).toBe("dev-build");
    expect(makeInfo("2.5.0-new-sync.1", "v2.4.0", "", "").kind).toBe("branch-build");
  });
});

describe("parseRelease", () => {
  it("reads a GitHub response", () => {
    const info = parseRelease(release, "2.4.0");
    expect(info.latest).toBe("v2.5.0");
    expect(info.url).toBe(release.html_url);
    expect(info.notes).toBe("Notes");
  });

  it("falls back to the releases page for a missing or non-https link", () => {
    expect(parseRelease({ tag_name: "v1.0.0" }, "1.0.0").url).toBe(RELEASES_PAGE);
    expect(parseRelease({ tag_name: "v1.0.0", html_url: "http://x" }, "1.0.0").url).toBe(
      RELEASES_PAGE,
    );
  });

  it("rejects odd answers", () => {
    expect(() => parseRelease([], "1.0.0")).toThrow(UpdateError);
    expect(() => parseRelease({ tag_name: "latest" }, "1.0.0")).toThrow(/can't read/);
  });
});

describe("check", () => {
  it("returns the release", async () => {
    const info = await check("2.4.0", stubFetch(200, release));
    expect(summary(info).headline).toBe("Heritara v2.5.0 is available.");
  });

  it("maps each failure to its message", async () => {
    expect(await errorOf(check("1.0.0", stubFetch(404, {})))).toBe(
      "No Heritara releases are published yet.",
    );
    expect(await errorOf(check("1.0.0", stubFetch(403, {})))).toMatch(/Try again in an hour/);
    expect(await errorOf(check("1.0.0", stubFetch(429, {})))).toMatch(/Try again in an hour/);
    expect(await errorOf(check("1.0.0", stubFetch(500, {})))).toBe(
      "GitHub answered with error 500. Try again later.",
    );
    expect(await errorOf(check("1.0.0", stubFetch(200, "not json", true)))).toMatch(/can't read/);
    const offline = (async () => {
      throw new TypeError("Load failed");
    }) as typeof fetch;
    expect(await errorOf(check("1.0.0", offline))).toBe(
      "Can't reach GitHub: Load failed. Check the internet connection, the computer's date and time, and any antivirus or VPN that inspects web traffic.",
    );
    const timedOut = (async () => {
      throw new DOMException("Aborted", "AbortError");
    }) as typeof fetch;
    expect(await errorOf(check("1.0.0", timedOut))).toBe(
      "Can't reach GitHub: no answer after 10 seconds. Check the internet connection.",
    );
  });
});

describe("summary", () => {
  it("has the text for every case", () => {
    const s = (cur: string, latest: string) => summary(makeInfo(cur, latest, "", ""));
    expect(s("2.5.0", "v2.5.0")).toEqual({
      headline: "Heritara is up to date.",
      detail: "v2.5.0 is the latest release.",
    });
    expect(s("0.0.0-dev", "v2.5.0").detail).toBe(
      "You are running v0.0.0-dev. The latest release is v2.5.0.",
    );
    expect(s("2.5.0-new-sync.1", "v2.4.0").headline).toBe("This is a test build.");
    expect(offersReleasePage(makeInfo("2.5.0", "v2.5.0", "", ""))).toBe(false);
  });
});
