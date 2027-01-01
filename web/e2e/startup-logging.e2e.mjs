import { strict as assert } from "node:assert";
import { test } from "node:test";
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { createServer } from "node:http";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const DIST = join(REPO_ROOT, "web", "dist");
const CONTENT_TYPES = {
  ".css": "text/css",
  ".html": "text/html",
  ".js": "text/javascript",
  ".wasm": "application/wasm",
};

function browserLaunchOptions() {
  const options = { headless: true };
  if (process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE) {
    options.executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
  }
  if (typeof process.getuid === "function" && process.getuid() === 0) {
    options.args = ["--no-sandbox"];
  }
  return options;
}

async function launchBrowser() {
  try {
    return await chromium.launch(browserLaunchOptions());
  } catch (error) {
    const message = error?.message || String(error);
    if (/executable|could not find|not found|does not exist|ENOENT/i.test(message)) {
      return null;
    }
    throw error;
  }
}

test("Web の起動を Debug ログが阻害しない", { timeout: 600_000 }, async (t) => {
  if (!existsSync(join(DIST, "index.html"))) {
    const npm = process.platform === "win32" ? "npm.cmd" : "npm";
    const built = spawnSync(npm, ["run", "build"], {
      cwd: join(REPO_ROOT, "web"),
      stdio: "inherit",
    });
    assert.equal(built.status, 0, "Web をビルドできません");
  }
  const server = createServer((request, response) => {
    const path = new URL(request.url, "http://localhost").pathname.replace(/^\/+/, "");
    const file = join(DIST, path || "index.html");
    if (!file.startsWith(DIST) || !existsSync(file)) {
      response.writeHead(404);
      response.end("not found");
      return;
    }
    response.writeHead(200, {
      "content-type": CONTENT_TYPES[extname(file)] ?? "application/octet-stream",
    });
    response.end(readFileSync(file));
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  let browser = null;
  try {
    browser = await launchBrowser();
    if (!browser) {
      t.skip("Chromium が見つからないため E2E をスキップします");
      return;
    }
    const page = await browser.newPage();
    let debugLogs = 0;
    const errors = [];
    page.on("console", (message) => {
      if (message.type() === "log" || message.type() === "debug") debugLogs++;
      if (message.type() === "error") errors.push(message.text());
    });
    page.on("pageerror", (error) => errors.push(String(error)));

    const started = Date.now();
    await page.goto(`http://127.0.0.1:${server.address().port}/?demo=1`, {
      waitUntil: "commit",
      timeout: 10_000,
    });
    await page.waitForFunction(
      () => ["ready", "error"].includes(document.body.dataset.snowfairy),
      null,
      { timeout: 20_000 },
    );
    const state = await page.evaluate(() => ({
      status: document.body.dataset.snowfairy,
      text: document.body.innerText,
    }));
    const elapsedMs = Date.now() - started;
    t.diagnostic(`status=${state.status} elapsedMs=${elapsedMs} debugLogs=${debugLogs}`);
    assert.equal(state.status, "ready", `${state.text}\n${errors.join("\n")}`);
    assert.ok(debugLogs < 100, `起動時に ${debugLogs} 件の Debug ログを出力しました`);
  } finally {
    if (browser) await browser.close();
    await new Promise((resolve) => server.close(resolve));
  }
});
