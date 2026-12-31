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
// The public marketing, release documentation and bundled playground remain
// pinned to their released baseline until independently refreshed. A newer
// workspace candidate (including a platform-scoped release) is not global
// Latest and must not change these version labels or install instructions.
const siteRelease = "1.0.10";
const versionParts = version => version.split(".").map(Number);
const compareVersion = (left, right) => {
  const a = versionParts(left), b = versionParts(right);
  for (let i = 0; i < 3; i++) if (a[i] !== b[i]) return a[i] - b[i];
  return 0;
};
assert.ok(compareVersion(siteRelease, current) <= 0, "site release is newer than workspace");
for (const page of highlightPages) {
  const html = readFileSync(join(root, page), "utf8");
  const label = page === "playground/index.html" ? `wang ${siteRelease}</span>` : `v${siteRelease}</a>`;
  assert.ok(html.includes(label), `stale released-site version label on ${page}`);
}
assert.ok(app.includes(`FALLBACK_VERSION = "v${siteRelease}"`));
const releasedDocs = readFileSync(join(root, "docs/index.html"), "utf8");
assert.ok(releasedDocs.includes(`本页对应 Wang ${siteRelease} 正式版`));
assert.ok(releasedDocs.includes(`blob/v${siteRelease}/docs/platform-capabilities.md`));
assert.ok(releasedDocs.includes(`--use v${siteRelease}`));
// Independently generated API reference is the checked-out compiler inventory,
// not a claim that this version is the official global download.
const apiReference = readFileSync(join(root, "docs/api/index.html"), "utf8");
assert.ok(apiReference.includes(`Wang ${current} · stdlib`), "stale generated candidate API reference");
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
assert.ok(releaseSync.includes("$repo = 'neko233-com/wang-lang'"));
assert.ok(releaseSync.includes('gh api "repos/$repo/releases$route"'));
assert.ok(!/repos\/neko233-com\/wang(?:-lang)?\/releases/.test(releaseSync));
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

// Exercise actual picker source with mocked exact global/scoped metadata and
// no network. Existing site source version labels remain unchanged.
async function check(_label, fn){await fn();}
const g='v1.0.10',m='v1.0.11';const targets=['x86_64-pc-windows-msvc.msi','aarch64-pc-windows-msvc.msi','x86_64-unknown-linux-musl.tar.gz','aarch64-unknown-linux-musl.tar.gz','aarch64-apple-darwin.tar.gz'];
function row(tag,channel,ts){return {tag_name:tag,draft:false,prerelease:false,channel,assets:[...ts.map(t=>`wang-${tag.slice(1)}-${t}`),'SHA256SUMS'].map(name=>({name,size:1024,browser_download_url:`https://github.com/neko233-com/wang-lang/releases/download/${tag}/${name}`}))}}
const full=row(g,'global',targets),partial=row(m,'macos-arm64',[targets[4]]);
function control(dataset={}){return {dataset,classList:{toggle(){},add(){},remove(){}},setAttribute(){},removeAttribute(){},closest(){return null},addEventListener(n,f){this[n]=f},querySelector(){return this;}}}
async function ui({latest=full,catalogue=[partial,full],offline=false}){
 const os=['windows','macos','linux'].map(os=>control({os}));const arch=['x64','arm64'].map(arch=>control({arch}));const select=Object.assign(control(),{options:arch.map(b=>({value:b.dataset.arch}))});
 const version=control(),hero=control(),dl=control(),list=control(),command=control(),header=Object.assign(control(),{innerHTML:'site source 1.0.11'});const footer=Object.assign(control(),{textContent:'site source 1.0.11'});
 const nodes={'#archSelect':select,'#versionSelect':version,'#downloadBtn':dl,'#heroDownloadBtn':hero,'#assetList':list,'#heroInstall':command,'#headerVersion':header,'#footerVersion':footer};
 const calls=[];runInNewContext(app,{navigator:{platform:'MacIntel'},window:{addEventListener(){}},document:{querySelector:k=>nodes[k]||null,querySelectorAll:k=>({'.os-tab':os,'.arch':arch}[k]||[])},localStorage:{getItem:k=>k.includes('mirror')?'github':JSON.stringify({releases:[partial]}),setItem(){}},fetch:async url=>{calls.push(url);if(url==='releases.json')return{ok:true,json:async()=>catalogue};if(url.endsWith('/latest')){if(offline)throw Error('offline');return{ok:true,json:async()=>latest}}throw Error('unexpected URL')}});
 await new Promise(r=>setImmediate(r));return {os,version,hero,dl,list,command,header,footer,calls};
}
await check('actual DOM picker defaults complete despite newer scoped first, explicit Mac pinned, unsupported scope refuses',async()=>{const u=await ui({});assert.equal(u.version.value,g);assert.ok(u.hero.href.endsWith(targets[4]));assert.ok(u.command.textContent.endsWith(g));assert.equal(u.header.innerHTML,'site source 1.0.11');assert.equal(u.footer.textContent,'site source 1.0.11');assert.ok(u.version.innerHTML.includes('仅 macOS ARM64'));u.version.value=m;u.version.change();assert.ok(u.hero.href.includes(m));assert.ok(u.command.textContent.endsWith(m));u.os[0].click();assert.equal(u.hero.href,'#download');assert.ok(u.command.textContent.includes('未提供'));u.os[2].click();assert.equal(u.hero.href,'#download');u.version.value=g;u.version.change();assert.ok(u.hero.href.endsWith(targets[2]));assert.ok(u.command.textContent.endsWith(g));assert.deepEqual(u.calls,['releases.json','https://api.github.com/repos/neko233-com/wang-lang/releases/latest']);});
await check('same candidate uses explicit stale static default only if transport unavailable',async()=>{const u=await ui({offline:true});assert.equal(u.version.value,g);assert.ok(u.version.innerHTML.includes('未刷新'));assert.ok(u.command.textContent.endsWith(g));});
await check('successful incomplete or missing sidecar latest refuses, no static fallback',async()=>{for(const latest of [partial,{...full,assets:full.assets.slice(0,-1)}]){const u=await ui({latest});assert.equal(u.hero.href,'#download');assert.ok(u.command.textContent.includes('未提供'));}});
await check('unapproved Mac scope absent, invalid static metadata never adds arbitrary selected tag',async()=>{const u=await ui({catalogue:[full,{...partial,channel:undefined}]});assert.equal(u.version.value,g);assert.ok(!u.version.innerHTML.includes(m));});

await check('retired Intel Mac is not surfaced and historical exact target is explicit', async()=>{
 const historical=row('v1.0.7','history',['x86_64-apple-darwin.tar.gz',targets[0]]);
 const u=await ui({catalogue:[historical,full]});assert.equal(u.version.value,g);
 assert.ok(!u.list.innerHTML.includes('x86_64-apple-darwin'));
 u.version.value=historical.tag_name;u.version.change();assert.equal(u.hero.href,'#download');
 u.os[0].click();assert.ok(u.hero.href.endsWith(targets[0]));
});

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
