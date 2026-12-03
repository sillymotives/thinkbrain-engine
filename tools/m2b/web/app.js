"use strict";

// Only the trusted embedded qualification corpus crosses this temporary boundary.
window.runQualification = async function () {
  const start = performance.now();
  const response = await fetch("/probe.wasm");
  if (!response.ok) throw new Error("WASM asset unavailable");
  const bytes = await response.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const startupMs = performance.now() - start;
  const replayStart = performance.now();
  const count = instance.exports.tb_m2a_probe_run();
  if (count <= 0 || count > 32 * 1024 * 1024) throw new Error("invalid report length");
  const reportBytes = new Uint8Array(count);
  for (let i = 0; i < count; i++) {
    const byte = instance.exports.tb_m2a_probe_byte(i);
    if (byte < 0 || byte > 255) throw new Error("invalid report byte");
    reportBytes[i] = byte;
  }
  if (instance.exports.tb_m2a_probe_byte(count) !== -1) {
    throw new Error("out-of-bounds read did not fail");
  }
  const report = new TextDecoder("utf-8", { fatal: true }).decode(reportBytes);
  const parsed = JSON.parse(report);
  if (parsed.traces.length !== 12 ||
      JSON.stringify(parsed.unsigned) !== JSON.stringify(["0", "9007199254740993", "18446744073709551615"]) ||
      JSON.stringify(parsed.signed) !== JSON.stringify(["-9223372036854775808", "-9007199254740993", "0",
        "9007199254740993", "9223372036854775807"])) {
    throw new Error("invalid corpus or decimal boundary");
  }
  for (const value of [...parsed.unsigned, ...parsed.signed]) {
    if (typeof value !== "string" || BigInt(value).toString() !== value) {
      throw new Error("lossy decimal representation");
    }
  }
  return { report, startup_ms: startupMs, replay_ms: performance.now() - replayStart };
};
