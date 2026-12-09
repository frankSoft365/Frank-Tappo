#!/usr/bin/env node
// Builds latest.json for the Tauri updater from this machine's release bundles.
// Run after `npm run tauri build` (with TAURI_SIGNING_PRIVATE_KEY set), then
// upload the manifest next to the bundle assets of the GitHub release:
//   node scripts/update-manifest.mjs
//   gh release create v<version> --title ... <setup.exe> <setup.exe.sig> ... src-tauri/target/release/latest.json
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const conf = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8"));
const version = conf.version;
const targetDir = join(root, "src-tauri/target");
const baseUrl = `https://github.com/frankSoft365/Frank-Tappo/releases/download/v${version}`;
const arch = process.arch === "arm64" ? "aarch64" : process.arch === "ia32" ? "i686" : "x86_64";
const setupArch = arch === "x86_64" ? "x64" : arch === "i686" ? "x86" : "arm64";
const versionPattern = version.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// `tauri build --target <triple>` writes under target/<triple>/release/bundle,
// while a host build writes under target/release/bundle; look in both.
const bundleRoots = [];
if (existsSync(join(targetDir, "release/bundle"))) {
  bundleRoots.push(join(targetDir, "release/bundle"));
}
if (existsSync(targetDir)) {
  for (const name of readdirSync(targetDir)) {
    if (name === "release") continue;
    const candidate = join(targetDir, name, "release/bundle");
    if (existsSync(candidate)) bundleRoots.push(candidate);
  }
}
if (bundleRoots.length === 0) {
  console.error(`no release bundles found under ${targetDir}`);
  process.exit(1);
}

const platforms = {};

function firstMatch(dir, pattern) {
  if (!existsSync(dir)) return null;
  return readdirSync(dir).find((name) => pattern.test(name)) ?? null;
}

function readSignature(sigPath) {
  if (!existsSync(sigPath)) {
    console.error(`missing ${sigPath} — build with TAURI_SIGNING_PRIVATE_KEY set`);
    process.exit(1);
  }
  return readFileSync(sigPath, "utf8").trim();
}

function assetUrl(name) {
  return `${baseUrl}/${encodeURIComponent(name)}`;
}

for (const bundleRoot of bundleRoots) {
  if (!platforms[`windows-${arch}`]) {
    const nsisDir = join(bundleRoot, "nsis");
    const setup = firstMatch(nsisDir, new RegExp(`_${versionPattern}_${setupArch}-setup\\.exe$`));
    if (setup) {
      platforms[`windows-${arch}`] = {
        signature: readSignature(join(nsisDir, `${setup}.sig`)),
        url: assetUrl(setup),
      };
    }
  }
  if (!platforms[`darwin-${arch}`]) {
    const macDir = join(bundleRoot, "macos");
    const appTar = firstMatch(macDir, /\.app\.tar\.gz$/);
    if (appTar) {
      platforms[`darwin-${arch}`] = {
        signature: readSignature(join(macDir, `${appTar}.sig`)),
        url: assetUrl(appTar),
      };
    }
  }
}

if (Object.keys(platforms).length === 0) {
  console.error(`no updater bundles found under ${bundleRoots.join(", ")}`);
  process.exit(1);
}

const manifest = {
  version,
  pub_date: new Date().toISOString().replace(/\.\d{3}Z$/, "Z"),
  platforms,
};
const out = join(root, "src-tauri/target/release/latest.json");
writeFileSync(out, `${JSON.stringify(manifest, null, 2)}\n`);
console.log(out);
