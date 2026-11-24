// Builds the GitHub link that Report a Problem opens. Only the version and OS go in the link.

import { REPOSITORY } from "./update-check";

export function reportProblemUrl(version: string, os: string): string {
  const params = new URLSearchParams({ template: "bug.yml", version, os });
  return `https://github.com/${REPOSITORY}/issues/new?${params.toString().replace(/\+/g, "%20")}`;
}
