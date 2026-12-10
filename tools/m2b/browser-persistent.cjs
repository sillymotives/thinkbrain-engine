// Real browser process restart; no HTTP server or retained WASM instance.
"use strict";
const assert = require("node:assert/strict");
const crypto = require("node:crypto");
const fs = require("node:fs");
const http = require("node:http");
const os = require("node:os");
const path = require("node:path");
const zlib = require("node:zlib");
const { chromium, firefox } = require("playwright");

function resolveChromiumPath() {
  if (process.env.CHROME_BIN) return process.env.CHROME_BIN;
  for (const candidate of [
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ]) {
    if (fs.existsSync(candidate)) return candidate;
  }
  return "/usr/bin/google-chrome";
}

async function main() {
  const [wasmPath, referencePath, evidencePath] = process.argv.slice(2);
  const wasm = fs.readFileSync(wasmPath);
  const reference = fs.readFileSync(referencePath, "utf8").trimEnd();
  const html = fs.readFileSync(path.join(__dirname, "web/index.html"));
  const app = fs.readFileSync(path.join(__dirname, "web/app.js"));
  const template = fs.readFileSync(path.join(__dirname, "web/sw.js"), "utf8");
  const version = crypto.createHash("sha256").update(html).update(app)
    .update(wasm).update(template).digest("hex");
  const cacheName = "thinkbrain-landfall-qualification-" + version;
  const worker = Buffer.from(template.replace("__ASSET_VERSION__", version));
  const compressed = zlib.gzipSync(wasm, { level: 9 });
  const assets = new Map([
    ["/", ["text/html; charset=utf-8", html]],
    ["/app.js", ["text/javascript; charset=utf-8", app]],
    ["/sw.js", ["text/javascript; charset=utf-8", worker]],
    ["/probe.wasm", ["application/wasm", compressed]],
  ]);
  let requests = 0;
  const server = http.createServer((req, res) => {
    requests++;
    const entry = assets.get(req.url);
    if (!entry || req.method !== "GET") {
      res.writeHead(404, { "Cache-Control": "no-store" });
      res.end();
      return;
    }
    const [type, data] = entry;
    const headers = { "Content-Type": type, "Content-Length": data.length,
      "Cache-Control": "no-store" };
    if (req.url === "/probe.wasm") headers["Content-Encoding"] = "gzip";
    res.writeHead(200, headers);
    res.end(data);
  });
  const engineName = process.env.BROWSER_ENGINE || "chromium";
  if (engineName !== "chromium" && engineName !== "firefox") {
    throw new Error(`Unsupported BROWSER_ENGINE=${engineName}; expected chromium or firefox`);
  }
  const engine = engineName === "firefox" ? firefox : chromium;
  const profile = fs.mkdtempSync(path.join(os.tmpdir(), "tb-landfall-"));
  const options =
    engineName === "firefox"
      ? (process.env.FIREFOX_BIN ? { executablePath: process.env.FIREFOX_BIN, headless: true } : { headless: true })
      : {
          executablePath: resolveChromiumPath(),
          headless: true,
          args: ["--no-sandbox", "--disable-background-networking"],
        };
  let context;
  try {
    await new Promise((resolve, reject) => {
      server.once("error", reject);
      server.listen(0, "127.0.0.1", resolve);
    });
    const origin = "http://127.0.0.1:" + server.address().port;
    context = await engine.launchPersistentContext(profile, options);
    const page = await context.newPage();
    await page.goto(origin + "/");
    const browserVersion = context.browser()?.version() || (engineName === "firefox" ? "Firefox" : "Chromium");
    const installation = await page.evaluate(async (expectedCache) => {
      const started = performance.now();
      await navigator.serviceWorker.register("/sw.js");
      await navigator.serviceWorker.ready;
      const cache = await caches.open(expectedCache);
      const entries = (await cache.keys()).map((request) => new URL(request.url).pathname).sort();
      return { install_ms: performance.now() - started, entries, keys: await caches.keys() };
    }, cacheName);
    await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
    assert.deepEqual(installation.entries, ["/", "/app.js", "/probe.wasm"]);
    assert.deepEqual(installation.keys, [cacheName]);
    assert.equal((await page.evaluate(() => window.runQualification())).report, reference);

    // Stop the process and server; only persistent browser storage survives.
    await context.close();
    context = undefined;
    await new Promise((resolve, reject) => server.close((err) => err ? reject(err) : resolve()));
    const requestsAtShutdown = requests;

    context = await engine.launchPersistentContext(profile, options);
    await context.setOffline(true);
    const offlinePage = await context.newPage();
    const start = Date.now();
    const navigation = await offlinePage.goto(origin + "/");
    if (engineName === "chromium") {
      assert.ok(navigation?.fromServiceWorker(), "cold navigation was not served by the worker");
    }
    await offlinePage.waitForFunction(() => typeof window.runQualification === "function");
    const cold = await offlinePage.evaluate(async () => {
      if (navigator.onLine || !navigator.serviceWorker.controller) {
        throw new Error("not a controlled offline page");
      }
      let blocked = false;
      try { await fetch("/uncached-network-check", { cache: "no-store" }); }
      catch { blocked = true; }
      if (!blocked) throw new Error("uncached request unexpectedly succeeded");
      return { ...await window.runQualification(), uncached_request_blocked: blocked };
    });
    const coldMs = Date.now() - start;
    assert.equal(cold.report, reference, "cold offline replay differs");
    const reload = await offlinePage.reload();
    if (engineName === "chromium") {
      assert.ok(reload?.fromServiceWorker(), "offline reload not served by worker");
    }
    await offlinePage.waitForFunction(() => typeof window.runQualification === "function");
    const repeated = await offlinePage.evaluate(() => window.runQualification());
    assert.equal(repeated.report, reference, "offline reload replay differs");

    // Negative boundary: a missing required asset must fail, not silently run old memory.
    const missingAssetRejected = await offlinePage.evaluate(async (expectedCache) => {
      const cache = await caches.open(expectedCache);
      if (!await cache.delete("/probe.wasm")) throw new Error("asset not present");
      const response = await fetch("/probe.wasm");
      if (response.status !== 503) throw new Error("missing asset not rejected");
      try { await window.runQualification(); }
      catch { return true; }
      return false;
    }, cacheName);
    assert.ok(missingAssetRejected);
    assert.equal(requests, requestsAtShutdown);
    const evidence = {
      browser_engine: engineName,
      browser_version: browserVersion, cache_version: version,
      cached_assets: installation.entries,
      cache_install_ms: installation.install_ms,
      raw_wasm_bytes: wasm.length, gzip_wasm_bytes: compressed.length,
      cold_offline_navigation_and_replay_ms: coldMs,
      cold_offline_startup_ms: cold.startup_ms, cold_offline_replay_ms: cold.replay_ms,
      reload_startup_ms: repeated.startup_ms, reload_replay_ms: repeated.replay_ms,
      browser_process_restarted: true, server_stopped: true, offline: true,
      uncached_request_blocked: cold.uncached_request_blocked,
      missing_cached_asset_rejected: missingAssetRejected,
      identical_native_report: true, fixture_seed_runs_per_replay: 12,
    };
    fs.writeFileSync(evidencePath, JSON.stringify(evidence, null, 2) + "\n");
    console.log(JSON.stringify(evidence, null, 2));
  } finally {
    if (context) await context.close();
    if (server.listening) await new Promise((resolve) => server.close(resolve));
    fs.rmSync(profile, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
