// Internal qualification runner: real Chromium, loopback-only gzip transfer,
// then execute all embedded fixtures with the browser context offline.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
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
  const compressed = zlib.gzipSync(wasm, { level: 9 });
  const server = http.createServer((req, res) => {
    if (req.url === "/probe.wasm") {
      res.writeHead(200, {
        "Content-Type": "application/wasm",
        "Content-Encoding": "gzip",
        "Content-Length": compressed.length,
        "Cache-Control": "no-store",
      });
      res.end(compressed);
    } else if (req.url === "/") {
      res.writeHead(200, { "Content-Type": "text/html" });
      res.end("<!doctype html><title>ThinkBrain M2a qualification</title>");
    } else {
      res.writeHead(404);
      res.end();
    }
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = "http://127.0.0.1:" + server.address().port;
  const engineName = process.env.BROWSER_ENGINE || "chromium";
  if (engineName !== "chromium" && engineName !== "firefox") {
    throw new Error(`Unsupported BROWSER_ENGINE=${engineName}; expected chromium or firefox`);
  }
  let browser;
  try {
    if (engineName === "firefox") {
      const ffOpts = { headless: true };
      if (process.env.FIREFOX_BIN) ffOpts.executablePath = process.env.FIREFOX_BIN;
      browser = await firefox.launch(ffOpts);
    } else {
      browser = await chromium.launch({
        executablePath: resolveChromiumPath(),
        headless: true,
        args: ["--no-sandbox", "--disable-background-networking"],
      });
    }
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.route("**/*", (route) => {
      if (route.request().url().startsWith(origin + "/")) return route.continue();
      return route.abort();
    });
    await page.goto(origin);
    const transfer = await page.evaluate(async () => {
      const start = performance.now();
      const response = await fetch("/probe.wasm");
      if (!response.ok) throw new Error("WASM transfer failed");
      window.probeBytes = await response.arrayBuffer();
      const elapsedMs = performance.now() - start;
      const resource = performance.getEntriesByName(response.url).at(-1);
      return {
        elapsed_ms: elapsedMs,
        encoded_body_bytes: resource.encodedBodySize,
        decoded_body_bytes: resource.decodedBodySize,
        transfer_bytes: resource.transferSize,
      };
    });
    assert.equal(transfer.encoded_body_bytes, compressed.length);
    assert.equal(transfer.decoded_body_bytes, wasm.length);
    await context.setOffline(true);
    const result = await page.evaluate(async () => {
      if (navigator.onLine) throw new Error("browser is not offline");
      let offlineRequestBlocked = false;
      try {
        await fetch("/offline-check", { cache: "no-store" });
      } catch {
        offlineRequestBlocked = true;
      }
      if (!offlineRequestBlocked) throw new Error("offline request unexpectedly succeeded");
      const start = performance.now();
      const { instance } = await WebAssembly.instantiate(window.probeBytes, {});
      const startupMs = performance.now() - start;
      const replayStart = performance.now();
      const count = instance.exports.tb_m2a_probe_run();
      if (count <= 0 || count > 32 * 1024 * 1024) throw new Error("invalid report length");
      const bytes = new Uint8Array(count);
      for (let i = 0; i < count; i++) {
        const byte = instance.exports.tb_m2a_probe_byte(i);
        if (byte < 0 || byte > 255) throw new Error("invalid report byte");
        bytes[i] = byte;
      }
      if (instance.exports.tb_m2a_probe_byte(count) !== -1) {
        throw new Error("out-of-bounds probe read did not fail");
      }
      const replayMs = performance.now() - replayStart;
      const report = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
      const parsed = JSON.parse(report);
      const unsigned = ["0", "9007199254740993", "18446744073709551615"];
      const signed = ["-9223372036854775808", "-9007199254740993", "0",
        "9007199254740993", "9223372036854775807"];
      if (JSON.stringify(parsed.unsigned) !== JSON.stringify(unsigned) ||
          JSON.stringify(parsed.signed) !== JSON.stringify(signed)) {
        throw new Error("64-bit JSON strings changed across WASM boundary");
      }
      for (const value of [...parsed.unsigned, ...parsed.signed]) {
        if (typeof value !== "string" || BigInt(value).toString() !== value) {
          throw new Error("decimal representation is not lossless");
        }
      }
      if (parsed.traces.length !== 12) throw new Error("missing fixture/seed coverage");
      for (const trace of parsed.traces) {
        const snapshot = JSON.parse(trace.initial_snapshot);
        if (snapshot.rng_seed !== trace.seed || typeof snapshot.step !== "string") {
          throw new Error("snapshot integer boundary changed");
        }
      }
      return { report, startup_ms: startupMs, replay_ms: replayMs,
        offline: !navigator.onLine, offline_request_blocked: offlineRequestBlocked };
    });
    assert.equal(result.report, reference, "WASM replay differs from native replay");
    const evidence = {
      browser_engine: engineName,
      browser_version: browser.version(),
      raw_wasm_bytes: wasm.length,
      gzip_wasm_bytes: compressed.length,
      transfer,
      startup_ms: result.startup_ms,
      replay_ms: result.replay_ms,
      offline: result.offline,
      offline_request_blocked: result.offline_request_blocked,
      identical_native_report: true,
      fixture_seed_runs: 12,
    };
    fs.writeFileSync(evidencePath, JSON.stringify(evidence, null, 2) + "\n");
    console.log(JSON.stringify(evidence, null, 2));
  } finally {
    if (browser) await browser.close();
    server.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
