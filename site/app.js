(() => {
  "use strict";

  const REPO = "neko233-com/wang-lang";
  const API = `https://api.github.com/repos/${REPO}/releases/latest`;
  const STABLE_TAG = /^v(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)$/;
  const MIRROR_KEY = "wang.mirror.v1";
  const FALLBACK_VERSION = "v1.0.10";

  const TARGETS = {
    windows: {
      x64: "x86_64-pc-windows-msvc",
      arm64: "aarch64-pc-windows-msvc",
    },
    macos: {
      arm64: "aarch64-apple-darwin",
    },
    linux: {
      x64: "x86_64-unknown-linux-musl",
      arm64: "aarch64-unknown-linux-musl",
    },
  };
  const PLATFORM_LABEL = { windows: "Windows", macos: "macOS (Apple Silicon)", linux: "Linux" };
  const MIRRORS = {
    github: { label: "GitHub 直连", prefix: "" },
    ghfast: { label: "ghfast.top", prefix: "https://ghfast.top/" },
    ghproxy: { label: "gh-proxy.com", prefix: "https://gh-proxy.com/" },
  };

  const initialOS = detectOS();
  let preferredDesktopArch = detectArch();
  const state = {
    os: initialOS,
    arch: initialOS === "macos" ? "arm64" : preferredDesktopArch,
    version: FALLBACK_VERSION,
    versionChosen: false,
    defaultTag: null,
    staleSnapshot: false,
    releases: [],
    release: null,
    asset: null,
    mirror: localStorage.getItem(MIRROR_KEY) || "auto",
    resolvedMirror: "github",
    probeToken: 0,
    loading: true,
  };

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));
  const fmtBytes = (n) => {
    if (!Number.isFinite(n) || n <= 0) return "—";
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
    return `${(n / 1024 / 1024).toFixed(1)} MB`;
  };
  const normalizeVersion = (tag) => String(tag || "").replace(/^v/, "");
  const displayVersion = (tag) => `v${normalizeVersion(tag)}`;

  function detectOS() {
    const ua = navigator.userAgent || "";
    const platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    if (/Win/i.test(platform) || /Windows/i.test(ua)) return "windows";
    if (/Mac/i.test(platform) || /Mac OS X/i.test(ua)) return "macos";
    return "linux";
  }

  function detectArch() {
    const ua = navigator.userAgent || "";
    const arch = (navigator.userAgentData && navigator.userAgentData.architecture) || "";
    if (/^(arm|arm64|aarch64)$/i.test(arch) || /ARM64|aarch64/i.test(ua)) return "arm64";
    return "x64";
  }

  function exactAsset(release, name) {
    const matches = (release.assets || []).filter(a => a && a.name === name);
    if (matches.length !== 1) return null;
    const a = matches[0];
    return Number.isSafeInteger(a.size) && a.size > 0 &&
      a.browser_download_url === `https://github.com/${REPO}/releases/download/${release.tag_name}/${name}` ? a : null;
  }

  function releaseAssets(release) {
    if (!release || !STABLE_TAG.test(release.tag_name) || !Array.isArray(release.assets)) return [];
    if (!exactAsset(release, "SHA256SUMS")) return [];
    return Object.values(TARGETS).flatMap(map => Object.values(map)).flatMap(target => {
      const ext = target.endsWith("-windows-msvc") ? "msi" : "tar.gz";
      const name = `wang-${normalizeVersion(release.tag_name)}-${target}.${ext}`;
      const asset = exactAsset(release, name);
      return asset ? [{ ...asset, version: release.tag_name, target, ext }] : [];
    });
  }

  function releaseRecord(release, channel) {
    if (!release || release.draft !== false || release.prerelease !== false || !STABLE_TAG.test(release.tag_name)) return null;
    const assets = releaseAssets(release);
    if (channel === "global" && assets.length !== 5) return null;
    if (channel === "history" && assets.length === 0) return null;
    if (channel === "macos-arm64") {
      if (assets.length !== 1 || assets[0].target !== TARGETS.macos.arm64) return null;
      const blocked = Object.values(TARGETS).flatMap(map => Object.values(map)).filter(t => t !== TARGETS.macos.arm64)
        .map(t => `wang-${normalizeVersion(release.tag_name)}-${t}.${t.endsWith("-windows-msvc") ? "msi" : "tar.gz"}`);
      if (release.assets.some(a => blocked.includes(a?.name))) return null;
    }
    if (!["global", "history", "macos-arm64"].includes(channel)) return null;
    return { ...release, channel, version: release.tag_name };
  }

  function assetFor(os, arch, release) {
    if (!release) return null;
    const target = TARGETS[os] && TARGETS[os][arch];
    if (!target) return null;
    return releaseAssets(release).find((asset) => asset.target === target) || null;
  }

  function hasAssetFor(os, arch) {
    return Boolean(assetFor(os, arch, state.release));
  }

  function preferredArch(os, desired) {
    if (os === "macos") return "arm64";
    if (hasAssetFor(os, desired)) return desired;
    if (hasAssetFor(os, "x64")) return "x64";
    return desired;
  }

  function releaseFor(tag) {
    return state.releases.find((r) => r.tag_name === tag || r.tag === tag) || null;
  }

  function currentAssetUrl(asset, mirrorKey = state.resolvedMirror) {
    if (!asset) return "";
    const m = MIRRORS[mirrorKey] || MIRRORS.github;
    return `${m.prefix}${asset.browser_download_url}`;
  }

  function setMirrorStatus(message, kind = "") {
    const el = $("#mirrorStatus");
    if (!el) return;
    el.textContent = message;
    el.className = `mirror-status ${kind}`.trim();
  }

  function normalizeCatalogue(data) {
    if (!Array.isArray(data)) throw new Error("invalid release catalogue");
    const seen = new Set();
    const rows = data.map(row => {
      const release = releaseRecord(row, row?.channel);
      if (!release || seen.has(release.tag_name)) throw new Error("invalid or duplicate release record");
      seen.add(release.tag_name);
      return release;
    });
    const defaults = rows.filter(row => row.channel === "global");
    if (defaults.length !== 1) throw new Error("missing or ambiguous global release");
    return { defaultTag: defaults[0].tag_name, records: [defaults[0], ...rows.filter(r => r !== defaults[0])] };
  }

  async function loadReleases() {
    let catalogue = null;
    try {
      const res = await fetch("releases.json", { cache: "no-store" });
      if (res.ok) catalogue = normalizeCatalogue(await res.json());
    } catch { /* no accepted static snapshot */ }
    let response;
    try {
      response = await fetch(API, { headers: { Accept: "application/vnd.github+json" }, cache: "no-store" });
    } catch { /* transport unavailable */ }
    if (response?.ok) {
      try {
        const latest = releaseRecord(await response.json(), "global");
        if (!latest || catalogue?.records.some(r => r.tag_name === latest.tag_name && r.channel === "macos-arm64")) throw new Error("official Latest is not a complete unscoped desktop release");
        const others = (catalogue?.records || []).filter(r => r.tag_name !== latest.tag_name).map(r => r.channel === "global" ? { ...r, channel: "history" } : r);
        state.defaultTag = latest.tag_name;
        state.releases = [latest, ...others];
      } catch {
        // A successful malformed/partial Latest must not silently select an older version.
        state.releases = [];
        state.defaultTag = null;
        setMirrorStatus("官方 Latest 不是完整稳定版本，暂停默认下载", "err");
      }
    } else if (catalogue) {
      state.staleSnapshot = true;
      state.defaultTag = catalogue.defaultTag;
      state.releases = catalogue.records;
      setMirrorStatus("GitHub Latest 不可读，显示站点已同步的历史快照", "warn");
    }
    state.loading = false;
    if (!state.releases.length) {
      state.releases = [{ tag_name: FALLBACK_VERSION, assets: [], fallback: true }];
      state.defaultTag = null;
    }
    hydrateVersions();
  }

  function hydrateVersions() {
    const select = $("#versionSelect");
    const tags = state.releases.map((r) => r.tag_name);
    const latest = state.defaultTag || FALLBACK_VERSION;
    state.version = state.versionChosen && tags.includes(state.version) ? state.version : latest;
    if (select) {
      select.innerHTML = tags.map((tag) => {
        const r = state.releases.find((x) => x.tag_name === tag);
        const suffix = r && r.fallback ? " · 不可下载" : r?.channel === "macos-arm64" ? " · 仅 macOS ARM64" : (r && r.tag_name === state.defaultTag ? (state.staleSnapshot ? " · 全平台快照（未刷新）" : " · 全平台默认") : " · 历史版本");
        return `<option value="${escapeAttr(tag)}">${escapeHtml(displayVersion(tag))}${suffix}</option>`;
      }).join("");
      select.value = state.version;
    }
    // Header/footer identify the site source, not the selected download.
    syncRelease();
  }

  function syncRelease() {
    state.release = releaseFor(state.version) || state.releases[0] || null;
    state.arch = preferredArch(state.os, preferredDesktopArch);
    state.asset = assetFor(state.os, state.arch, state.release);
    syncArchControls();
    renderDownload();
    renderHero();
    renderAssets();
    scheduleProbe();
  }

  function syncArchControls() {
    const allowed = TARGETS[state.os];
    $$(".arch").forEach((btn) => {
      btn.hidden = btn.disabled = !allowed[btn.dataset.arch];
      btn.classList.toggle("active", btn.dataset.arch === state.arch);
    });
    const archSelect = $("#archSelect");
    if (archSelect) {
      Array.from(archSelect.options).forEach((opt) => {
        opt.hidden = !allowed[opt.value];
        opt.disabled = opt.hidden || !hasAssetFor(state.os, opt.value);
      });
      archSelect.value = state.arch;
    }
  }

  function renderDownload() {
    const osLabel = PLATFORM_LABEL[state.os];
    const archLabel = state.arch;
    const release = state.release;
    const asset = state.asset;
    const title = $("#dlTitle");
    const meta = $("#dlMeta");
    const kicker = $("#dlKicker");
    const btn = $("#downloadBtn");

    if (kicker) kicker.textContent = `${osLabel.toUpperCase()} · ${archLabel.toUpperCase()}`;
    if (title) title.textContent = `wang ${displayVersion(state.version)}`;

    if (!release || release.fallback || !asset) {
      if (meta) {
        meta.textContent = release && release.fallback
          ? "暂时无法读取版本列表，请稍后重试。"
          : `${osLabel} ${archLabel} 暂无对应产物，请选择其他版本。`;
      }
      if (btn) {
        btn.classList.add("disabled");
        btn.href = `https://github.com/${REPO}/releases`;
        btn.target = "_blank";
        btn.rel = "noreferrer";
        btn.querySelector("span").textContent = "查看 Releases";
      }
      return;
    }

    if (meta) {
      meta.textContent = `${fmtBytes(asset.size)} · ${asset.name} · SHA256SUMS 随 Release 提供`;
    }
    if (btn) {
      btn.classList.remove("disabled");
      btn.href = currentAssetUrl(asset);
      btn.target = "_blank";
      btn.rel = "noreferrer";
      btn.querySelector("span").textContent = "下载";
    }
    setMirrorStatus(state.mirror === "auto" ? "自动测速中…" : `手动 · ${MIRRORS[state.mirror].label}`);
  }

  function renderHero() {
    const meta = $("#heroDownloadMeta");
    const btn = $("#heroDownloadBtn");
    const install = $("#heroInstall");
    if (meta) meta.textContent = `${PLATFORM_LABEL[state.os]} · ${state.arch}`;
    if (btn) {
      if (state.asset) {
        btn.href = currentAssetUrl(state.asset);
        btn.target = "_blank";
        btn.rel = "noreferrer";
        btn.querySelector(".btn-label").textContent = "下载 Wang";
      } else {
        btn.href = "#download";
        btn.removeAttribute("target");
        btn.removeAttribute("rel");
        btn.querySelector(".btn-label").textContent = "查看下载";
      }
    }
    if (install) {
      if (!state.asset || !state.release || !STABLE_TAG.test(state.release.tag_name)) {
        install.textContent = "当前版本未提供此平台安装包";
      } else {
        const tag = state.release.tag_name;
        // All displayed commands are pinned to the selected same-tag asset.
        install.textContent = state.os === "windows"
          ? `powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://wang.neko233.com/install.ps1 -OutFile install.ps1; .\\install.ps1 -Version ${tag}"`
          : `curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --version ${tag}`;
      }
    }
  }

  function renderAssets() {
    const list = $("#assetList");
    if (!list) return;
    const filter = ($("#assetFilter") && $("#assetFilter").value) || "all";
    const rows = [];
    for (const release of state.releases) {
      for (const asset of releaseAssets(release)) {
        const platform = Object.entries(TARGETS).find(([, map]) => Object.values(map).includes(asset.target));
        const platformKey = platform ? platform[0] : "wasm";
        if (filter !== "all" && filter !== platformKey) continue;
        rows.push({ release, asset, platform: platformKey });
      }
    }
    if (!rows.length) {
      list.innerHTML = `<p class="asset-empty">${state.loading ? "正在读取 Release 列表…" : "暂无可列出的产物。发布完成后会自动出现。"}</p>`;
      return;
    }
    list.innerHTML = rows.map(({ release, asset, platform }) => {
      const url = currentAssetUrl(asset);
      return `<div class="asset-row">
        <span class="platform">${escapeHtml(displayVersion(release.tag_name))} · ${platform === "wasm" ? "Wasm" : PLATFORM_LABEL[platform]}</span>
        <span class="size">${fmtBytes(asset.size)}</span>
        <span class="kind">${escapeHtml(asset.name.split(".").pop())}</span>
        <a href="${escapeAttr(url)}" target="_blank" rel="noreferrer">下载 ↗</a>
      </div>`;
    }).join("");
  }

  function scheduleProbe() {
    const token = ++state.probeToken;
    if (state.mirror !== "auto" || !state.asset) {
      state.resolvedMirror = state.mirror === "auto" ? "github" : state.mirror;
      if (state.asset) {
        const btn = $("#downloadBtn");
        if (btn) btn.href = currentAssetUrl(state.asset);
        const hero = $("#heroDownloadBtn");
        if (hero && hero.querySelector(".btn-label").textContent === "下载 Wang") hero.href = currentAssetUrl(state.asset);
      }
      if (state.asset) setMirrorStatus(`手动 · ${MIRRORS[state.mirror].label}`, "ok");
      return;
    }
    setMirrorStatus("自动测速中…");
    const url = state.asset.browser_download_url;
    const keys = ["github", "ghfast", "ghproxy"];
    Promise.all(keys.map(async (key) => {
      const started = performance.now();
      await probe(`${MIRRORS[key].prefix}${url}`, 3600);
      return { key, ms: Math.round(performance.now() - started) };
    })).then((results) => {
      if (token !== state.probeToken) return;
      results.sort((a, b) => a.ms - b.ms);
      state.resolvedMirror = results[0].key;
      localStorage.setItem(MIRROR_KEY, state.mirror);
      const btn = $("#downloadBtn");
      if (btn && state.asset) btn.href = currentAssetUrl(state.asset);
      const hero = $("#heroDownloadBtn");
      if (hero && state.asset && hero.querySelector(".btn-label").textContent === "下载 Wang") {
        hero.href = currentAssetUrl(state.asset);
      }
      setMirrorStatus(`自动 · ${MIRRORS[state.resolvedMirror].label} · ${results[0].ms}ms`, "ok");
    }).catch(() => {
      if (token !== state.probeToken) return;
      state.resolvedMirror = "github";
      setMirrorStatus("自动 · GitHub 直连（镜像探测超时）", "err");
    });
  }

  function probe(url, timeout) {
    return new Promise((resolve, reject) => {
      const ctrl = new AbortController();
      const timer = setTimeout(() => { ctrl.abort(); reject(new Error("timeout")); }, timeout);
      fetch(url, { method: "HEAD", mode: "no-cors", cache: "no-store", signal: ctrl.signal })
        .then(() => { clearTimeout(timer); resolve(); })
        .catch((err) => { clearTimeout(timer); reject(err); });
    });
  }

  function selectOS(os, source) {
    if (!TARGETS[os]) return;
    state.os = os;
    $$(".os-tab").forEach((tab) => {
      const active = tab.dataset.os === os;
      tab.classList.toggle("active", active);
      tab.setAttribute("aria-selected", active ? "true" : "false");
    });
    syncRelease();
    if (source === "hero") {
      // Keep hero and download panel in lockstep.
    }
  }

  function selectArch(arch) {
    if (!TARGETS[state.os][arch]) return;
    if (state.os !== "macos") preferredDesktopArch = arch;
    syncRelease();
  }

  function bindUI() {
    $$(".os-tab").forEach((tab) => tab.addEventListener("click", () => selectOS(tab.dataset.os, tab.closest("#heroDownload") ? "hero" : "panel")));
    $$(".arch").forEach((btn) => btn.addEventListener("click", () => selectArch(btn.dataset.arch)));

    const archSelect = $("#archSelect");
    if (archSelect) archSelect.addEventListener("change", () => selectArch(archSelect.value));

    const versionSelect = $("#versionSelect");
    if (versionSelect) versionSelect.addEventListener("change", () => {
      state.versionChosen = true;
      state.version = versionSelect.value;
      syncRelease();
    });

    const mirrorSelect = $("#mirrorSelect");
    if (mirrorSelect) {
      mirrorSelect.value = state.mirror;
      mirrorSelect.addEventListener("change", () => {
        state.mirror = mirrorSelect.value;
        localStorage.setItem(MIRROR_KEY, state.mirror);
        scheduleProbe();
      });
    }

    const filter = $("#assetFilter");
    if (filter) filter.addEventListener("change", renderAssets);

    const navToggle = $("#navToggle");
    const nav = $(".nav");
    if (navToggle && nav) navToggle.addEventListener("click", () => {
      const open = nav.classList.toggle("open");
      navToggle.setAttribute("aria-expanded", open ? "true" : "false");
    });
    $$(".nav a").forEach((a) => a.addEventListener("click", () => nav && nav.classList.remove("open")));

    const header = $(".site-header");
    const onScroll = () => header && header.classList.toggle("scrolled", window.scrollY > 16);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });

    $$(".copy-btn").forEach((btn) => btn.addEventListener("click", async () => {
      const target = $(btn.dataset.copy);
      if (!target) return;
      const text = target.textContent.trim();
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        const ta = document.createElement("textarea");
        ta.value = text; document.body.appendChild(ta); ta.select();
        document.execCommand("copy"); ta.remove();
      }
      const old = btn.textContent;
      btn.textContent = "已复制";
      setTimeout(() => { btn.textContent = old; }, 1600);
    }));

    // Code tabs
    $$(".file-tab").forEach((tab) => tab.addEventListener("click", () => {
      $$(".file-tab").forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");
      const which = tab.dataset.file;
      $("#codePlayer").classList.toggle("hidden", which !== "player");
      $("#codeServer").classList.toggle("hidden", which !== "server");
      const term = $("#terminalLines");
      if (!term) return;
      if (which === "server") {
        term.innerHTML = `<span class="t-dim">[wang] watching 2 module(s)</span>
<span class="t-out">room=lobby gen=1</span>
<span class="t-out">room=lobby gen=1</span>
<span class="t-hot">[wanglib] unload old + install new: app v0.2.0 (2 module(s)) in 1 ms</span>
<span class="t-out">room=boss-room gen=1</span>
<span class="t-cursor">▊</span>`;
      } else {
        term.innerHTML = `<span class="t-dim">[wang] watching 1 module(s)</span>
<span class="t-out">buff -> 200</span>
<span class="t-out">kind class = type</span>
<span class="t-out">method command = buff</span>
<span class="t-cursor">▊</span>`;
      }
    }));

    // Reveal on scroll
    if ("IntersectionObserver" in window) {
      const io = new IntersectionObserver((entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) { entry.target.classList.add("in"); io.unobserve(entry.target); }
        });
      }, { threshold: .12, rootMargin: "0px 0px -40px 0px" });
      $$(".reveal").forEach((el) => io.observe(el));
    } else {
      $$(".reveal").forEach((el) => el.classList.add("in"));
    }
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }
  function escapeAttr(s) { return escapeHtml(s); }

  async function init() {
    bindUI();
    selectOS(state.os, "init");
    await loadReleases();
    // loadReleases hydrates and syncs; run again after bind in case cache path skipped.
    if (!state.version) hydrateVersions();
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
