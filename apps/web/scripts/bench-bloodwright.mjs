#!/usr/bin/env node
// Compares the same Chrome binary launched through stock Playwright and
// Bloodwright's Playwright adapter. Each trial runs in a fresh worker process
// so launch timing and peak memory are clean.
import { execFile, execFileSync, spawn } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";

const FIXTURE = `<!doctype html>
<html>
  <head><title>Bloodwright benchmark</title></head>
  <body>
    <h1>Benchmark</h1>
    <input id="q" autocomplete="off" />
    <button id="go">Go</button>
    <div id="out"></div>
    <script>
      let count = 0;
      document.getElementById("go").addEventListener("click", () => {
        count += 1;
        document.getElementById("out").textContent =
          document.getElementById("q").value + ":" + count + ":clicked";
      });
    </script>
  </body>
</html>`;

const CHANNEL = process.env.BLOODWRIGHT_BENCH_CHANNEL ?? "chrome";

function browserArgs() {
  return process.platform === "darwin"
    ? ["--enable-features=WebGL", "--ignore-gpu-blocklist"]
    : ["--enable-features=WebGL", "--ignore-gpu-blocklist", "--use-gl=swiftshader"];
}

function parseArgs(argv) {
  const options = { runs: 5, warmup: 1, json: undefined, markdown: undefined };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--runs") options.runs = Number(argv[++i]);
    else if (arg === "--warmup") options.warmup = Number(argv[++i]);
    else if (arg === "--json") options.json = argv[++i];
    else if (arg === "--markdown") options.markdown = argv[++i];
    else if (arg === "--worker") return { worker: argv[++i] };
    else if (arg === "--smoke") options.runs = 1;
    else throw new Error("Unknown option: " + arg);
  }
  if (!Number.isInteger(options.runs) || options.runs < 1) throw new Error("--runs must be >= 1");
  if (!Number.isInteger(options.warmup) || options.warmup < 0)
    throw new Error("--warmup must be >= 0");
  return options;
}

function readLinuxPssKb(pid) {
  try {
    const rollup = readFileSync(`/proc/${pid}/smaps_rollup`, "utf8");
    const match = rollup.match(/^Pss:\s+(\d+)\s+kB/m);
    if (match) return Number(match[1]);
  } catch {}
  try {
    const status = readFileSync(`/proc/${pid}/status`, "utf8");
    const match = status.match(/^VmRSS:\s+(\d+)\s+kB/m);
    if (match) return Number(match[1]);
  } catch {}
  return 0;
}

const execFileAsync = promisify(execFile);

function parseProcessTable(output) {
  return output
    .trim()
    .split("\n")
    .map((line) => line.trim().split(/\s+/).map(Number))
    .filter((row) => row.length === 3 && row.every(Number.isFinite));
}

async function sampleTreeBytes(rootPid) {
  const rows =
    process.platform === "linux"
      ? []
      : parseProcessTable((await execFileAsync("ps", ["-axo", "pid=,ppid=,rss="])).stdout);
  const children = new Map();
  for (const [pid, ppid] of rows) {
    if (!children.has(ppid)) children.set(ppid, []);
    children.get(ppid).push(pid);
  }
  const queue = [rootPid];
  const seen = new Set();
  let totalKb = 0;
  while (queue.length > 0) {
    const pid = queue.shift();
    if (seen.has(pid)) continue;
    seen.add(pid);
    if (process.platform === "linux") totalKb += readLinuxPssKb(pid);
    else {
      const row = rows.find(([candidate]) => candidate === pid);
      if (row) totalKb += row[2];
    }
    for (const child of children.get(pid) ?? []) queue.push(child);
  }
  return totalKb * 1024;
}

async function runWorker(engine) {
  const { chromium: stockChromium } = await import("@playwright/test");
  const { chromium: bloodChromium } = await import("bloodwright-core");
  const server = createServer((request, response) => {
    response.writeHead(200, { "content-type": "text/html; charset=utf-8" });
    response.end(FIXTURE);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const url = `http://127.0.0.1:${address.port}/`;

  const launch = () => {
    if (engine === "stock") {
      return stockChromium.launch({ headless: true, channel: CHANNEL, args: browserArgs() });
    }
    if (engine === "bloodwright") {
      return bloodChromium.launch({
        headless: true,
        channel: CHANNEL,
        engine: "chromium",
        args: browserArgs(),
      });
    }
    return bloodChromium.launch({ headless: true, engine: "blood" });
  };

  let peakBytes = 0;
  let sampling = false;
  const sampler = setInterval(async () => {
    if (sampling) return;
    sampling = true;
    try {
      peakBytes = Math.max(peakBytes, await sampleTreeBytes(process.pid));
    } catch {
      // A process can exit between ps and the per-pid reads; skip that sample.
    } finally {
      sampling = false;
    }
  }, 75);
  const t0 = performance.now();
  let browser;
  try {
    browser = await launch();
    const launchMs = performance.now() - t0;
    const pageStarted = performance.now();
    const context = await browser.newContext();
    const page = await context.newPage();
    await page.goto(url, { waitUntil: "load" });
    await page.fill("#q", "fy");
    await page.click("#go");
    const output = await page.textContent("#out");
    if (output !== "fy:1:clicked") throw new Error("Unexpected fixture state: " + output);
    const workloadMs = performance.now() - pageStarted;
    const totalMs = performance.now() - t0;
    await context.close().catch(() => {});
    const closing = browser;
    browser = undefined;
    await closing.close().catch(() => {});
    clearInterval(sampler);
    return { engine, launchMs, workloadMs, totalMs, peakBytes };
  } finally {
    clearInterval(sampler);
    if (browser) await browser.close().catch(() => {});
    await new Promise((resolve) => server.close(resolve));
  }
}

function runWorkerProcess(engine) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [fileURLToPath(import.meta.url), "--worker", engine], {
      stdio: ["ignore", "pipe", "inherit"],
    });
    let stdout = "";
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
    });
    child.on("exit", (code) => {
      if (code !== 0) return reject(new Error(`${engine} worker exited with ${code}`));
      const lines = stdout.trim().split("\n");
      resolve(JSON.parse(lines.at(-1)));
    });
    child.on("error", reject);
  });
}

function median(values) {
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0 ? (sorted[mid - 1] + sorted[mid]) / 2 : sorted[mid];
}

function summarize(results, engine) {
  const rows = results.filter((result) => result.engine === engine);
  return {
    runs: rows.length,
    launchMs: median(rows.map((row) => row.launchMs)),
    workloadMs: median(rows.map((row) => row.workloadMs)),
    totalMs: median(rows.map((row) => row.totalMs)),
    peakMiB: median(rows.map((row) => row.peakBytes / (1024 * 1024))),
  };
}

const ENGINE_LABELS = {
  stock: "Stock Playwright + Chrome",
  bloodwright: "Bloodwright + Chrome",
  blood: "Bloodwright + Blood Browser",
};

function engineKeys(summary) {
  return ["stock", "bloodwright", ...(summary.blood ? ["blood"] : [])];
}

function markdownReport(summary) {
  const keys = engineKeys(summary);
  const stock = summary.stock;
  const pct = (next, base) => {
    const change = ((next - base) / base) * 100;
    return (change >= 0 ? "+" : "") + change.toFixed(1) + "%";
  };
  const header = ["Metric", ...keys.map((key) => ENGINE_LABELS[key]), "Last vs. stock"];
  const rows = [
    ["Launch (ms)", "launchMs"],
    ["Workload (ms)", "workloadMs"],
    ["Total (ms)", "totalMs"],
    ["Peak memory (MiB)", "peakMiB"],
  ];
  const lines = [`| ${header.join(" | ")} |`, `| --- | ${keys.map(() => "---:").join(" | ")} |`];
  for (const [label, metric] of rows) {
    const values = keys.map((key) => summary[key][metric]);
    lines.push(
      `| ${label} | ${values.map((value) => value.toFixed(1)).join(" | ")} | ${pct(values.at(-1), stock[metric])} |`,
    );
  }
  return lines.join("\n");
}

function bloodBrowserAvailable() {
  if (process.env.BLOODWRIGHT_BROWSER_PATH) return true;
  try {
    execFileSync("which", ["blood-browser"], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

async function main() {
  const options = parseArgs(process.argv.slice(2));
  if (options.worker) {
    const result = await runWorker(options.worker);
    console.log(JSON.stringify(result));
    return;
  }
  const engines = ["stock", "bloodwright"];
  if (bloodBrowserAvailable()) engines.push("blood");
  else console.error("blood-browser not found on PATH; skipping the Blood Browser arm.");
  const results = [];
  for (let run = 0; run < options.warmup + options.runs; run += 1) {
    const order = run % 2 === 0 ? engines : [...engines].reverse();
    for (const engine of order) {
      const result = await runWorkerProcess(engine);
      if (run >= options.warmup) results.push(result);
    }
  }
  const summary = {
    channel: CHANNEL,
    browserArgs: browserArgs(),
    stock: summarize(results, "stock"),
    bloodwright: summarize(results, "bloodwright"),
    ...(engines.includes("blood") ? { blood: summarize(results, "blood") } : {}),
    results,
  };
  const report = markdownReport(summary);
  console.log(report);
  if (options.markdown) writeFileSync(options.markdown, report + "\n");
  if (options.json) writeFileSync(options.json, JSON.stringify(summary, null, 2) + "\n");
}

await main();
