// Publishes a new Deckless version on GitHub Releases, from which the app updates itself.
//
//   npm run release -- 1.1.0             # build, commit, tag, push, create the release
//   npm run release -- 1.1.0 --dry-run   # everything up to the release files, then undo
//
// Steps: checks → version in package.json / Cargo.toml / tauri.conf.json → "Unreleased"
// in CHANGELOG.md becomes the notes of this version → signed build (updater artifacts) →
// latest.json → commit "Release vX" + tag → push → GitHub release with the installer,
// its signature, latest.json and Deckless-Setup.exe (stable name for download links).
//
// The signing key is read from %USERPROFILE%\.deckless-release\updater.key (or the path in
// DECKLESS_UPDATER_KEY). It never goes into the repository. Without it no update can be
// signed, and installed apps only accept updates signed with it.
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = "Filiphajekk/deck";
const PRODUCT = "Deckless";

/** The text under "## Unreleased" up to the next version heading. */
export function unreleasedNotes(changelog) {
  const m = /^## Unreleased[^\n]*\n([\s\S]*?)(?=^## |(?![\s\S]))/m.exec(changelog);
  return m ? m[1].trim() : "";
}

/** CHANGELOG with the Unreleased notes moved under a heading for `version`. */
export function changelogFor(changelog, version, date) {
  const notes = unreleasedNotes(changelog);
  return changelog.replace(
    /^## Unreleased[^\n]*\n[\s\S]*?(?=^## |(?![\s\S]))/m,
    () => `## Unreleased\n\n## ${version} – ${date}\n\n${notes}\n\n`,
  );
}

export function parseVersion(v) {
  const m = /^(\d+)\.(\d+)\.(\d+)$/.exec(v ?? "");
  return m ? m.slice(1).map(Number) : null;
}

export function isNewer(a, b) {
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] > b[i];
  return false;
}

function fail(msg) {
  console.error(`\n✖ ${msg}`);
  process.exit(1);
}
function step(msg) {
  console.log(`\n▶ ${msg}`);
}
function git(...a) {
  return execFileSync("git", a, { encoding: "utf8" }).trim();
}
/** Runs a program without a shell (no quoting surprises); `.cmd` shims go through cmd. */
function run(cmd, a, env = {}) {
  const r = spawnSync(cmd, a, {
    stdio: "inherit",
    shell: cmd === "npx",
    env: { ...process.env, ...env },
  });
  return r.status === 0;
}
function read(p) {
  return readFileSync(p, "utf8");
}

function setVersions(v) {
  const pkg = JSON.parse(read("package.json"));
  pkg.version = v;
  writeFileSync("package.json", JSON.stringify(pkg, null, 2) + "\n");

  const lock = JSON.parse(read("package-lock.json"));
  lock.version = v;
  if (lock.packages?.[""]) lock.packages[""].version = v;
  writeFileSync("package-lock.json", JSON.stringify(lock, null, 2) + "\n");

  const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
  conf.version = v;
  writeFileSync("src-tauri/tauri.conf.json", JSON.stringify(conf, null, 2) + "\n");

  const cargo = read("src-tauri/Cargo.toml");
  const cargoNew = cargo.replace(/^(\[package\][^[]*?^version = )"[^"]*"/m, `$1"${v}"`);
  if (!cargoNew.includes(`version = "${v}"`)) fail("version not found in Cargo.toml");
  writeFileSync("src-tauri/Cargo.toml", cargoNew);

  const cargoLock = read("src-tauri/Cargo.lock");
  const lockNew = cargoLock.replace(
    /(\[\[package\]\]\r?\nname = "deckless"\r?\nversion = )"[^"]*"/,
    `$1"${v}"`,
  );
  if (lockNew === cargoLock) fail('package "deckless" not found in Cargo.lock');
  writeFileSync("src-tauri/Cargo.lock", lockNew);
}

async function main() {
  const args = process.argv.slice(2);
  const dryRun = args.includes("--dry-run");
  const version = args.find((a) => !a.startsWith("--"));

  // ---- checks ------------------------------------------------------------------------
  const next = parseVersion(version);
  if (!next) fail("usage: npm run release -- <major.minor.patch> [--dry-run]");
  const current = JSON.parse(read("src-tauri/tauri.conf.json")).version;
  if (!isNewer(next, parseVersion(current))) fail(`${version} is not newer than ${current}`);
  const tag = `v${version}`;

  const keyPath =
    process.env.DECKLESS_UPDATER_KEY ?? join(homedir(), ".deckless-release", "updater.key");
  if (!existsSync(keyPath)) fail(`signing key not found: ${keyPath}`);

  const changelog = read("CHANGELOG.md");
  const notes = unreleasedNotes(changelog);
  if (!notes) fail('CHANGELOG.md has nothing under "## Unreleased"');

  if (!dryRun) {
    if (git("rev-parse", "--abbrev-ref", "HEAD") !== "main") fail("releases are made from main");
    if (git("status", "--porcelain")) fail("commit or stash your changes first");
    if (git("tag", "--list", tag)) fail(`tag ${tag} already exists`);
    if (git("ls-remote", "--tags", "origin", tag)) fail(`tag ${tag} already exists on GitHub`);
    if (spawnSync("gh", ["auth", "status"]).status !== 0)
      fail("GitHub CLI is not logged in (gh auth login)");
  }

  // ---- version, changelog, build -------------------------------------------------------
  const touched = [
    "package.json",
    "package-lock.json",
    "src-tauri/tauri.conf.json",
    "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock",
    "CHANGELOG.md",
  ];
  const backup = Object.fromEntries(touched.map((f) => [f, read(f)]));
  const restore = () => touched.forEach((f) => writeFileSync(f, backup[f]));
  const abort = (msg) => {
    restore();
    fail(`${msg}\n  (versions and CHANGELOG.md were put back)`);
  };

  const date = new Date().toISOString().slice(0, 10);
  step(`${current} → ${version}`);
  setVersions(version);
  writeFileSync("CHANGELOG.md", changelogFor(changelog, version, date));

  step("Building the signed installer");
  const extraConf = join(tmpdir(), "deckless-release.conf.json");
  writeFileSync(extraConf, JSON.stringify({ bundle: { createUpdaterArtifacts: true } }));
  const built = run("npx", ["tauri", "build", "--config", `"${extraConf}"`], {
    TAURI_SIGNING_PRIVATE_KEY: read(keyPath).trim(),
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "",
  });
  if (!built) abort("the build failed");

  const bundle = "src-tauri/target/release/bundle/nsis";
  const setupName = `${PRODUCT}_${version}_x64-setup.exe`;
  const setup = join(bundle, setupName);
  const sigFile = `${setup}.sig`;
  if (!existsSync(setup) || !existsSync(sigFile)) abort(`the build did not produce ${sigFile}`);
  const signature = read(sigFile).trim();

  const out = join("release", tag);
  rmSync(out, { recursive: true, force: true });
  mkdirSync(out, { recursive: true });
  copyFileSync(setup, join(out, setupName));
  copyFileSync(sigFile, join(out, `${setupName}.sig`));
  copyFileSync(setup, join(out, `${PRODUCT}-Setup.exe`));
  writeFileSync(join(out, "notes.md"), notes + "\n");
  const url = `https://github.com/${REPO}/releases/download/${tag}/${setupName}`;
  const platform = { signature, url };
  const latest = {
    version,
    notes,
    pub_date: new Date().toISOString().replace(/\.\d+Z$/, "Z"),
    platforms: { "windows-x86_64": platform, "windows-x86_64-nsis": platform },
  };
  writeFileSync(join(out, "latest.json"), JSON.stringify(latest, null, 2) + "\n");
  step(`Release files are in ${out}`);

  if (dryRun) {
    restore();
    console.log("\n✔ Dry run done; versions and CHANGELOG.md were put back. Nothing was pushed.");
    return;
  }

  // ---- commit, tag, push, GitHub release ---------------------------------------------
  step("Commit, tag and push");
  git("add", ...touched);
  git("commit", "-m", `Release ${tag}`);
  git("tag", "-a", tag, "-m", `${PRODUCT} ${version}`);
  if (!run("git", ["push", "origin", "main"]) || !run("git", ["push", "origin", tag]))
    fail("push failed; the release commit and tag exist locally, push them and rerun gh");

  step("Creating the GitHub release");
  const created = run("gh", [
    "release",
    "create",
    tag,
    "--repo",
    REPO,
    "--title",
    `${PRODUCT} ${version}`,
    "--notes-file",
    join(out, "notes.md"),
    "--verify-tag",
    join(out, setupName),
    join(out, `${setupName}.sig`),
    join(out, "latest.json"),
    join(out, `${PRODUCT}-Setup.exe`),
  ]);
  if (!created) fail(`gh release create failed; the files are in ${out}`);

  step("Checking what installed apps will see");
  const res = await fetch(`https://github.com/${REPO}/releases/latest/download/latest.json`);
  const seen = res.ok ? await res.json() : null;
  if (seen?.version !== version)
    fail(`latest.json on GitHub says ${seen?.version ?? `HTTP ${res.status}`}, not ${version}`);
  console.log(`\n✔ ${PRODUCT} ${version} is out: https://github.com/${REPO}/releases/tag/${tag}`);
  console.log("  Installed apps offer it in Settings → Updates and in the bar in the editor.");
}

const isMain =
  process.argv[1] &&
  resolve(fileURLToPath(import.meta.url)).toLowerCase() === resolve(process.argv[1]).toLowerCase();
if (isMain) {
  await main();
}
