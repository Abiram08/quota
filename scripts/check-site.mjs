// Checks every page of the product site in headless Chrome, at desktop and
// phone width, and fails on what a visitor would notice:
//   - a script error
//   - the page scrolls sideways
//   - content in <main> that never becomes visible (opacity 0 or hidden by script)
//   - a local link, image, script or stylesheet that does not exist
//   - an icon (<use href="#id">) whose symbol is missing
//
//   node scripts/check-site.mjs [--shots <dir>] [--site <dir>]
//
// Needs Chrome or Edge installed. Nothing leaves this PC: pages load from
// disk, and requests to other hosts are blocked.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, writeFileSync, mkdirSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const arg = (name) => (process.argv.includes(name) ? process.argv[process.argv.indexOf(name) + 1] : null);
const site = resolve(arg("--site") ?? join(dirname(fileURLToPath(import.meta.url)), "..", "site"));
const shots = arg("--shots");
const pages = readdirSync(site).filter((f) => f.endsWith(".html"));
const browsers = [
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
  "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
];
const browser = browsers.find((b) => existsSync(b));
if (!browser) { console.error("check-site: no Chrome or Edge found"); process.exit(2); }

const port = 9300 + Math.floor(Math.random() * 600);
const profile = mkdtempSync(join(tmpdir(), "quota-site-"));
const proc = spawn(browser, ["--headless=new", `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--hide-scrollbars", "--no-first-run", "about:blank"], { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let ready = false;
for (let i = 0; i < 60 && !ready; i++) { try { await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(); ready = true; } catch { await sleep(200); } }
const target = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: "PUT" })).json();
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
let seq = 0; const waits = new Map(); const events = [];
ws.addEventListener("message", (m) => { const d = JSON.parse(m.data); if (d.id && waits.has(d.id)) { waits.get(d.id)(d); waits.delete(d.id); } else if (d.method) events.push(d); });
const send = (method, params = {}) => new Promise((r) => { const i = ++seq; waits.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
const evaluate = async (expression) => (await send("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true })).result.result.value;

await send("Page.enable"); await send("Runtime.enable");
// Pages load from disk; nothing goes out (the GitHub numbers stay hidden, as they do offline).
await send("Network.enable");
await send("Network.setBlockedURLs", { urls: ["http://*", "https://*"] });

const sizes = [["desktop", 1440, 900, 1, false], ["phone", 390, 844, 3, true]];
const failures = [];
for (const page of pages) {
  for (const [size, width, height, dpr, mobile] of sizes) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: dpr, mobile });
    events.length = 0;
    await send("Page.navigate", { url: pathToFileURL(join(site, page)).href });
    for (let i = 0; i < 100 && !events.some((e) => e.method === "Page.loadEventFired"); i++) await sleep(100);
    await evaluate("document.fonts.ready.then(() => 1)");
    // Scroll through once, as a reader would, then wait out the entrance animations.
    await evaluate("new Promise(async r => { for (let y = 0; y < document.body.scrollHeight; y += 500) { scrollTo(0, y); await new Promise(s => setTimeout(s, 40)); } scrollTo(0, 0); setTimeout(r, 1500); })");
    const where = `${page} (${size})`;
    for (const e of events.filter((e) => e.method === "Runtime.exceptionThrown")) {
      const d = e.params.exceptionDetails;
      failures.push(`${where}: script error: ${d.exception?.description?.split("\n")[0] || d.text}`);
    }
    const sideways = await evaluate("document.documentElement.scrollWidth - innerWidth");
    if (sideways > 0) failures.push(`${where}: scrolls sideways by ${sideways}px`);
    const hidden = await evaluate(`[...document.querySelectorAll("main *")]
      .filter(el => el.closest("[hidden],[aria-hidden=true],.pmore,template") === null && (el.textContent.trim() || el.matches("svg,img")))
      .filter(el => { const s = getComputedStyle(el); return s.visibility !== "hidden" && s.display !== "none" && Number(s.opacity) === 0; })
      .map(el => el.tagName.toLowerCase() + (el.className && typeof el.className === "string" ? "." + el.className.split(" ")[0] : "") + ": " + el.textContent.trim().slice(0, 40))
      .slice(0, 5)`);
    for (const h of hidden) failures.push(`${where}: never becomes visible: ${h}`);
    const missingIcons = await evaluate(`[...new Set([...document.querySelectorAll("use")].map(u => u.getAttribute("href")))].filter(h => h.startsWith("#") && !document.getElementById(h.slice(1)))`);
    for (const m of missingIcons) failures.push(`${where}: icon ${m} has no symbol`);
    if (size === "desktop") {
      const refs = await evaluate(`[...document.querySelectorAll("a[href],link[href],script[src],img[src]")].map(e => e.getAttribute("href") ?? e.getAttribute("src"))`);
      for (const ref of refs) {
        if (/^(https?:|mailto:|#|data:)/.test(ref)) continue;
        const file = ref.split("#")[0].split("?")[0];
        if (file && !existsSync(join(site, file))) failures.push(`${where}: missing local file ${ref}`);
      }
    }
    if (shots) {
      mkdirSync(shots, { recursive: true });
      const h = Math.ceil((await send("Page.getLayoutMetrics")).result.cssContentSize.height);
      const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: true, clip: { x: 0, y: 0, width, height: Math.min(h, 16000), scale: 1 } });
      writeFileSync(join(shots, `${page.replace(".html", "")}-${size}.png`), Buffer.from(shot.result.data, "base64"));
    }
  }
}
ws.close(); proc.kill();
if (failures.length) {
  console.error(failures.map((f) => "FAIL  " + f).join("\n"));
  console.error(`\n${failures.length} problem(s) on the site`);
  process.exit(1);
}
console.log(`site OK: ${pages.length} pages at desktop and phone width`);
