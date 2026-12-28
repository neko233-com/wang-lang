#!/usr/bin/env node
// Static smoke test for the Wang website. No external dependencies.
import { existsSync, readFileSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { runInNewContext } from "node:vm";
import assert from "node:assert/strict";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "site");
const required = [
  "index.html",
  "engine/index.html",
  "styles.css",
  "app.js",
  "docs/index.html",
  "docs/docs.css",
  "tutorial/index.html",
  "playground/index.html",
  "highlight/index.html",
  "assets/wang-highlight.js",
  "assets/wang-highlight.css",
  "playground/wang_wasm.wasm",
  "playground/bundle.json",
  "releases.json",
  "install.ps1",
  "install.sh",
  "assets/favicon.svg",
  "assets/og.svg",
  "404.html",
  "robots.txt",
  "sitemap.xml",
];
let failed = 0;
for (const rel of required) {
  const path = join(root, rel);
  if (!existsSync(path)) {
    console.error(`missing: site/${rel}`);
    failed++;
  }
}

const pages = ["index.html", "engine/index.html", "docs/index.html", "tutorial/index.html", "highlight/index.html", "404.html"];
for (const page of pages) {
  const path = join(root, page);
  if (!existsSync(path)) continue;
  const html = readFileSync(path, "utf8");
  const local = [...html.matchAll(/(?:href|src)="(\/(?!\/)[^"#?]*)/g)].map((m) => m[1]);
  for (const link of new Set(local)) {
    if (link === "/") continue;
    let target = join(root, link.split("?")[0]);
    if (link.endsWith("/")) target = join(target, "index.html");
    if (!existsSync(target)) {
      console.error(`broken local link in ${page}: ${link}`);
      failed++;
    }
  }
  if (!html.includes("<title>")) {
    console.error(`missing title in ${page}`);
    failed++;
  }
}

const highlightPages = ["index.html", "docs/index.html", "tutorial/index.html", "playground/index.html", "highlight/index.html"];
for (const page of highlightPages) {
  const html = readFileSync(join(root, page), "utf8");
  for (const asset of ["wang-highlight.js", "wang-highlight.css"]) {
    if (!html.includes(asset)) {
      console.error(`${page} does not load ${asset}`);
      failed++;
    }
  }
}

const playgroundHtml = readFileSync(join(root, "playground", "index.html"), "utf8");
for (const probe of ['id="highlight"', "WangHighlight.highlight", "paintEditor", "@media (max-width: 700px)", "42vh"]) {
  if (!playgroundHtml.includes(probe)) {
    console.error(`playground editor lost syntax highlighting or mobile layout: ${probe}`);
    failed++;
  }
}

const highlightCss = readFileSync(join(root, "assets", "wang-highlight.css"), "utf8");
for (const probe of ["@media (max-width: 700px)", "-webkit-overflow-scrolling: touch", "text-size-adjust: 100%"]) {
  if (!highlightCss.includes(probe)) {
    console.error(`wang-highlight.css missing mobile rule: ${probe}`);
    failed++;
  }
}

const docsCss = readFileSync(join(root, "docs", "docs.css"), "utf8");
for (const probe of ["minmax(0, 1fr)", "overflow-wrap: anywhere"]) {
  if (!docsCss.includes(probe)) {
    console.error(`docs.css missing mobile overflow guard: ${probe}`);
    failed++;
  }
}

const repoRoot = join(root, "..");
const mobileRequired = [
  "mobile/android/playground/AndroidManifest.xml",
  "mobile/android/playground/src/com/neko233/wang/playground/MainActivity.java",
  "mobile/android/playground/res/values/styles.xml",
  "mobile/android/playground/res/drawable/ic_launcher.xml",
  "scripts/build-apk.ps1",
];
for (const rel of mobileRequired) {
  if (!existsSync(join(repoRoot, rel))) {
    console.error(`missing Android playground file: ${rel}`);
    failed++;
  }
}
const manifest = readFileSync(join(repoRoot, "mobile/android/playground/AndroidManifest.xml"), "utf8");
for (const probe of ["com.neko233.wang.playground", "MainActivity", "Wang Playground"]) {
  if (!manifest.includes(probe)) {
    console.error(`AndroidManifest missing: ${probe}`);
    failed++;
  }
}

const app = readFileSync(join(root, "app.js"), "utf8");
const workspace = readFileSync(join(repoRoot, "Cargo.toml"), "utf8");
const current = workspace.match(/^\[workspace\.package\]\s+version\s*=\s*"(\d+\.\d+\.\d+)"/m)?.[1];
assert.ok(current, "missing Wang workspace version");
for (const page of highlightPages) {
  const html = readFileSync(join(root, page), "utf8");
  const label = page === "playground/index.html" ? `wang ${current}</span>` : `v${current}</a>`;
  assert.ok(html.includes(label), `stale version label on ${page}`);
}
assert.ok(app.includes(`FALLBACK_VERSION = "v${current}"`));
const engine = readFileSync(join(root, "engine/index.html"), "utf8");
assert.ok(engine.includes("BlackEngine 0.4.13"));
const docs = readFileSync(join(root, "docs/index.html"), "utf8");
assert.ok(docs.includes("版本 2。桌面、Web 和移动平台 SDK"));
assert.ok(docs.includes("platform-capabilities.md"));
assert.ok(engine.includes("https://github.com/neko233-com/BlackEngine"));
const installer = readFileSync(join(root, "install.sh"), "utf8");
assert.ok(installer.includes("aarch64-apple-darwin"));
assert.ok(!installer.includes("x86_64-apple-darwin"));
const releaseSync = readFileSync(join(repoRoot, "scripts", "sync-releases.ps1"), "utf8");
assert.ok(releaseSync.includes("repos/neko233-com/wang-mig/releases"));
assert.ok(!releaseSync.includes("repos/neko233-com/wang/releases"));
for (const probe of ["api.github.com", "releases.json", "ghfast.top", "gh-proxy.com", "versionSelect"]) {
  if (!app.includes(probe)) {
    console.error(`app.js missing expected download logic: ${probe}`);
    failed++;
  }
}

try {
  const releases = JSON.parse(readFileSync(join(root, "releases.json"), "utf8"));
  for (const release of releases) {
    for (const asset of release.assets) {
      assert.doesNotMatch(asset.name, /-x86_64-apple-darwin\./);
      assert.doesNotMatch(asset.browser_download_url, /-x86_64-apple-darwin\./);
    }
  }
  if (!Array.isArray(releases) || releases.length === 0) {
    console.error("releases.json must be a non-empty array");
    failed++;
  }
} catch (err) {
  console.error(`releases.json is not valid JSON: ${err.message}`);
  failed++;
}

// Exercise the actual picker with stale storage and a mixed-era API response.
// No network, native browser or third-party DOM package is required.
async function checkDownloads() {
  function control(dataset = {}) {
    return {
      dataset, classList: { toggle() {}, add() {}, remove() {} },
      setAttribute() {}, removeAttribute() {}, closest() { return null; },
      addEventListener(name, fn) { this[name] = fn; },
      querySelector() { return this; },
    };
  }
  const os = ["windows", "macos", "linux"].map(os => control({ os }));
  const arch = ["x64", "arm64"].map(arch => control({ arch }));
  const selects = Object.assign(control(), { options: arch.map(btn => ({ value: btn.dataset.arch })) });
  const versions = control(), hero = control(), download = control(), list = control();
  const nodes = { "#archSelect": selects, "#versionSelect": versions, "#downloadBtn": download,
    "#heroDownloadBtn": hero, "#assetList": list };
  const mac = "aarch64-apple-darwin.tar.gz", oldMac = "x86_64-apple-darwin.tar.gz";
  const win = "x86_64-pc-windows-msvc.msi", linux = "x86_64-unknown-linux-musl.tar.gz";
  function release(version, targets) {
    return { tag_name: "v" + version, assets: targets.map(target => {
      const name = `wang-${version}-${target}`;
      return { name, size: 48 * 1024 * 1024, browser_download_url: "https://example.test/" + name };
    }) };
  }
  const history = release("1.0.7", [oldMac, win, linux]);
  const releases = [release(current, [mac, win, linux, "aarch64-pc-windows-msvc.msi", "aarch64-unknown-linux-musl.tar.gz"]), history];
  runInNewContext(app, {
    navigator: { platform: "MacIntel" }, window: { addEventListener() {} },
    document: {
      querySelector: key => nodes[key] || null,
      querySelectorAll: key => ({ ".os-tab": os, ".arch": arch }[key] || []),
    },
    localStorage: {
      getItem: key => key.includes("mirror") ? "github" : JSON.stringify({ at: Date.now(), releases: [history] }),
      setItem() {},
    },
    fetch: async () => ({ ok: true, json: async () => releases }),
  });
  await new Promise(resolve => setImmediate(resolve));
  assert.equal(versions.value, "v" + current);
  assert.equal(selects.value, "arm64");
  assert.equal(arch[0].hidden && arch[0].disabled && selects.options[0].disabled, true);
  assert.ok(hero.href.endsWith(mac) && download.href.endsWith(mac));
  assert.ok(!list.innerHTML.includes(oldMac) && list.innerHTML.includes("48.0 MB"));
  versions.value = history.tag_name;
  versions.change();
  assert.equal(hero.href, "#download");
  assert.equal(selects.value, "arm64");
  versions.value = "v" + current;
  versions.change();
  os[0].click();
  assert.ok(download.href.endsWith(win) && !arch[0].hidden && !selects.options[0].disabled);
  os[1].click();
  assert.ok(download.href.endsWith(mac));
  os[2].click();
  assert.ok(download.href.endsWith(linux));
  arch[1].click();
  assert.ok(download.href.endsWith("aarch64-unknown-linux-musl.tar.gz"));
}
await checkDownloads();

const wasm = statSync(join(root, "playground", "wang_wasm.wasm")).size;
if (wasm < 100_000) {
  console.error(`playground wasm looks wrong: ${wasm} bytes`);
  failed++;
}

if (failed) {
  console.error(`site smoke failed: ${failed} issue(s)`);
  process.exit(1);
}
console.log(`site smoke ok: ${pages.length} pages, wasm ${(wasm / 1024).toFixed(0)} KB`);
