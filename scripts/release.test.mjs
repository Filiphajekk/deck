import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { changelogFor, isNewer, parseVersion, unreleasedNotes } from "./release.mjs";

const sample = `# Changelog

Intro.

## Unreleased

### Česky
- Nové A

### English
- New A

## 1.0.0 – 2026-11-28

- First
`;

describe("release script", () => {
  it("reads the Unreleased notes up to the previous version", () => {
    expect(unreleasedNotes(sample)).toBe("### Česky\n- Nové A\n\n### English\n- New A");
  });

  it("moves the notes under the new version and leaves Unreleased empty", () => {
    const out = changelogFor(sample, "1.1.0", "2026-12-01");
    expect(out).toContain("## Unreleased\n\n## 1.1.0 – 2026-12-01\n\n### Česky\n- Nové A");
    expect(out).toContain("## 1.0.0 – 2026-11-28\n\n- First");
    expect(unreleasedNotes(out)).toBe("");
  });

  it("works when Unreleased is the last section", () => {
    const only = "# C\n\n## Unreleased\n\n- X\n";
    expect(unreleasedNotes(only)).toBe("- X");
    expect(changelogFor(only, "1.0.0", "2026-11-28")).toBe(
      "# C\n\n## Unreleased\n\n## 1.0.0 – 2026-11-28\n\n- X\n\n",
    );
  });

  it("compares versions", () => {
    expect(parseVersion("1.2.3")).toEqual([1, 2, 3]);
    expect(parseVersion("1.2")).toBeNull();
    expect(isNewer([1, 0, 0], [0, 1, 0])).toBe(true);
    expect(isNewer([1, 0, 0], [1, 0, 0])).toBe(false);
    expect(isNewer([1, 9, 0], [1, 10, 0])).toBe(false);
  });

  it("the real CHANGELOG has an Unreleased section for new changes", () => {
    const real = readFileSync(new URL("../CHANGELOG.md", import.meta.url), "utf8");
    expect(real).toMatch(/^## Unreleased$/m);
  });
});
