// Tests the Report a Problem link: only the version and OS, correctly encoded.

import { describe, expect, it } from "vitest";
import { reportProblemUrl } from "./feedback";

describe("reportProblemUrl", () => {
  it("fills in the version and OS", () => {
    expect(reportProblemUrl("1.4.0", "macOS 26.1")).toBe(
      "https://github.com/TariqMK/Heritara/issues/new?template=bug.yml&version=1.4.0&os=macOS%2026.1",
    );
  });

  it("keeps a development version as it is", () => {
    expect(reportProblemUrl("0.0.0-dev", "Windows 10.0.26100")).toContain(
      "version=0.0.0-dev&os=Windows%2010.0.26100",
    );
  });
});
