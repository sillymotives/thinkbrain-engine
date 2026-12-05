// Test-only exp-1 overlay runner (not a Reader ABI): real Chromium, loopback-only gzip transfer,
// then execute the embedded exp-1 world with the browser context offline and compare with native bytes.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const http = require("node:http");
const zlib = require("node:zlib");
const { chromium } = require("playwright");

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
      res.end("<!doctype html><title>ThinkBrain exp-1 overlay proof</title>");
    } else {
      res.writeHead(404);
      res.end();
    }
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = "http://127.0.0.1:" + server.address().port;
  let browser;
  try {
    browser = await chromium.launch({
      executablePath: process.env.CHROME_BIN || "/usr/bin/google-chrome",
      headless: true,
      args: ["--no-sandbox", "--disable-background-networking"],
    });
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
      const count = instance.exports.tb_m3_exp1_probe_run();
      if (count <= 0 || count > 32 * 1024 * 1024) throw new Error("invalid report length");
      const bytes = new Uint8Array(count);
      for (let i = 0; i < count; i++) {
        const byte = instance.exports.tb_m3_exp1_probe_byte(i);
        if (byte < 0 || byte > 255) throw new Error("invalid report byte");
        bytes[i] = byte;
      }
      if (instance.exports.tb_m3_exp1_probe_byte(count) !== -1) {
        throw new Error("out-of-bounds probe read did not fail");
      }
      const replayMs = performance.now() - replayStart;
      const report = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
      const parsed = JSON.parse(report);
      if (parsed.probe !== "m3-exp1-overlay") throw new Error("wrong probe");
      if (parsed.profile !== "afef11d8c902fd8b8d4e458d5b71bca6f136b99471284ad1a7711d4ed9df6c36") {
        throw new Error("exp-1 profile identity changed");
      }
      if (parsed.traces.length !== 2) throw new Error("missing seed coverage");
      for (const trace of parsed.traces) {
        const snapshot = JSON.parse(trace.initial_snapshot);
        if (snapshot.rng_seed !== trace.seed || typeof snapshot.step !== "string") {
          throw new Error("snapshot integer boundary changed");
        }
        if (trace.steps.length !== 17) throw new Error("missing steps");
        const refused = trace.steps.filter((x) => x.expect === "R");
        if (refused.length !== 3 || refused.some((x) => x.outcome.status !== "refused" ||
            x.outcome.message !== "That action could not be completed.")) {
          throw new Error("rollback refusals changed");
        }
      }
      return { report, startup_ms: startupMs, replay_ms: replayMs,
        offline: !navigator.onLine, offline_request_blocked: offlineRequestBlocked };
    });
    assert.equal(result.report, reference, "exp-1 WASM replay differs from native replay");
    const evidence = {
      browser_version: browser.version(),
      raw_wasm_bytes: wasm.length,
      gzip_wasm_bytes: compressed.length,
      transfer,
      startup_ms: result.startup_ms,
      replay_ms: result.replay_ms,
      offline: result.offline,
      offline_request_blocked: result.offline_request_blocked,
      identical_native_report: true,
      seed_runs: 2, steps_per_run: 17,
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
