//! モック v2 拡張の宣言 UI が Web で動作することの E2E。
//!
//! 実 Host（snowfairy-host binary）と実ブラウザー（Chromium）を使う。モック拡張は
//! `v2-echo-extension` を `.snowfairy` package として `ext-install` し、再起動で
//! v2 接続させる。`host.v2panels.list` / `host.v2panels.action` は検証用 API
//! （WebSession.requestJson）で送り、描画は `v2-panels.ts` の HTML をページへ載せて
//! 実際のクリックで操作する。
//!
//! 実行: `npm run test:e2e`
//! Chromium が無い環境では skip する（CI は事前に install するため実行する）。

import { strict as assert } from "node:assert";
import { test } from "node:test";
import { spawn, spawnSync } from "node:child_process";
import {
  existsSync,
  mkdtempSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
  copyFileSync,
  chmodSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";
import { randomUUID, createHash } from "node:crypto";
import { chromium } from "playwright-core";
import { renderPanels } from "../src/v2-panels.ts";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const EXE = process.platform === "win32" ? ".exe" : "";
const HOST_BIN = join(REPO_ROOT, "target", "debug", `snowfairy-host${EXE}`);
const ECHO_BIN = join(REPO_ROOT, "target", "debug", `v2-echo-extension${EXE}`);
// package 内の実行ファイル名。Windows は拡張子が要る。
const ECHO_FILE = `echo${EXE}`;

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

async function waitFor(predicate, timeoutMs, message) {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const value = await predicate();
    if (value) return value;
    if (Date.now() > deadline) throw new Error(message);
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
}

function pythonBin() {
  for (const bin of ["python3", "python"]) {
    const probed = spawnSync(bin, ["--version"], { stdio: "ignore" });
    if (!probed.error) return bin;
  }
  throw new Error("python が見つかりません");
}

function sha256Hex(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

test(
  "モック v2 拡張の宣言 UI が Web で一覧・操作できる",
  { timeout: 600_000 },
  async (t) => {
    const temp = mkdtempSync(join(tmpdir(), "snowfairy-v2panels-e2e-"));
    const workspaceDir = join(temp, "workspace");
    mkdirSync(workspaceDir, { recursive: true });
    const stateDir = join(temp, "state");
    mkdirSync(stateDir, { recursive: true });

    if (!existsSync(HOST_BIN)) {
      const built = spawnSync("cargo", ["build", "--locked", "-p", "host-app", "--bin", "snowfairy-host"], {
        cwd: REPO_ROOT,
        stdio: "inherit",
      });
      assert.equal(built.status, 0, "snowfairy-host をビルドできません");
    }
    if (!existsSync(ECHO_BIN)) {
      const built = spawnSync(
        "cargo",
        ["build", "--locked", "-p", "host-extension-runtime", "--bin", "v2-echo-extension"],
        { cwd: REPO_ROOT, stdio: "inherit" },
      );
      assert.equal(built.status, 0, "v2-echo-extension をビルドできません");
    }

    // package を組み立てる。
    const packageDir = join(temp, "package");
    mkdirSync(packageDir, { recursive: true });
    const echoBytes = readFileSync(ECHO_BIN);
    const v2 = Buffer.from(
      JSON.stringify({ schema: 1, extension: "dev.example.echo", executable: ECHO_FILE, args: [] }),
    );
    const manifest = {
      schema: 1,
      kind: "extension",
      id: "dev.example.echo",
      version: "0.1.0",
      requires: [],
      files: [
        { path: "v2.json", sha256: sha256Hex(v2) },
        { path: ECHO_FILE, sha256: sha256Hex(echoBytes) },
      ],
    };
    writeFileSync(join(packageDir, "manifest.json"), JSON.stringify(manifest));
    writeFileSync(join(packageDir, "v2.json"), v2);
    copyFileSync(ECHO_BIN, join(packageDir, ECHO_FILE));
    // コピーでは実行権限が落ちることがあるため付け直す。
    if (process.platform !== "win32") chmodSync(join(packageDir, ECHO_FILE), 0o755);
    const packagePath = join(temp, "echo.snowfairy");
    const zipped = spawnSync(
      pythonBin(),
      [
        "-c",
        [
          "import json, sys, zipfile",
          "package, manifest_path, v2_path, echo_path, echo_name = sys.argv[1:6]",
          "manifest = json.loads(open(manifest_path, encoding='utf-8').read())",
          "with zipfile.ZipFile(package, 'w', zipfile.ZIP_STORED) as archive:",
          "    archive.writestr('manifest.json', json.dumps(manifest).encode('utf-8'))",
          "    archive.write(v2_path, 'v2.json')",
          "    archive.write(echo_path, echo_name)",
        ].join("; "),
        packagePath,
        join(packageDir, "manifest.json"),
        join(packageDir, "v2.json"),
        join(packageDir, ECHO_FILE),
        ECHO_FILE,
      ],
      { stdio: "inherit" },
    );
    assert.equal(zipped.status, 0, "package を組み立てられません");

    // wasm バインディングを temp へ作る。
    const bindingsDir = join(temp, "bindings");
    mkdirSync(bindingsDir, { recursive: true });
    const wasm = join(REPO_ROOT, "target", "wasm32-unknown-unknown", "web", "web.wasm");
    const built = spawnSync(
      "cargo",
      ["build", "--locked", "-p", "app-web-wasm", "--target", "wasm32-unknown-unknown", "--profile", "web"],
      { cwd: REPO_ROOT, stdio: "inherit" },
    );
    assert.equal(built.status, 0, "web wasm をビルドできません");
    const bound = spawnSync(
      "wasm-bindgen",
      ["--target", "web", "--out-dir", bindingsDir, "--out-name", "snowfairy_ui", wasm],
      { stdio: "inherit" },
    );
    assert.equal(bound.status, 0, "wasm-bindgen を実行できません");
    copyFileSync(join(REPO_ROOT, "apps", "web", "e2e", "harness.html"), join(bindingsDir, "harness.html"));

    const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
    const server = createServer((request, response) => {
      const path = new URL(request.url, "http://localhost").pathname.replace(/^\/+/, "");
      const file = join(bindingsDir, path);
      if (!file.startsWith(bindingsDir) || !existsSync(file)) {
        response.writeHead(404);
        response.end("not found");
        return;
      }
      const extension = file.slice(file.lastIndexOf("."));
      response.writeHead(200, { "content-type": types[extension] ?? "application/octet-stream" });
      response.end(readFileSync(file));
    });
    await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
    const pagePort = server.address().port;

    const startHost = () => {
      const inviteFile = join(temp, `invite-${randomUUID()}.txt`);
      const host = spawn(
        HOST_BIN,
        [
          "--workspace",
          workspaceDir,
          "--certificate",
          join(temp, "host.der"),
          "--listen",
          "127.0.0.1:0",
          "--state-directory",
          stateDir,
          "--invite-url",
          inviteFile,
          "--development-extensions",
        ],
        { stdio: ["pipe", "pipe", "inherit"] },
      );
      let output = "";
      host.stdout.on("data", (chunk) => {
        output += chunk.toString();
      });
      return { host, inviteFile, outputLines: () => output.split("\n") };
    };

    let running = startHost();
    const browser = await launchBrowser();
    if (!browser) {
      running.host.kill();
      await new Promise((resolve) => server.close(resolve));
      rmSync(temp, { recursive: true, force: true });
      t.skip("Chromium が見つからないため E2E をスキップします");
      return;
    }
    try {
      // package を導入する。v2 接続は再起動で反映される。
      await waitFor(() => existsSync(running.inviteFile), 120_000, "招待 URL が発行されません");
      running.host.stdin.write(`ext-install "${packagePath}"\n`);
      await waitFor(
        () => running.outputLines().some((line) => line.includes("installed=dev.example.echo")),
        60_000,
        "package を導入できません",
      );
      running.host.kill();
      await new Promise((resolve) => {
        const timer = setTimeout(resolve, 10_000);
        running.host.once("exit", () => {
          clearTimeout(timer);
          resolve();
        });
      });

      // 再起動すると v2 拡張が spawn され、台帳へ接続する。
      running = startHost();
      await waitFor(() => existsSync(running.inviteFile), 120_000, "招待 URL が発行されません");
      const invite = readFileSync(running.inviteFile, "utf-8").trim();
      assert.ok(invite.startsWith("snowfairy://connect?"));
      const workspaceId = await waitFor(
        () =>
          running
            .outputLines()
            .map((line) => line.split(/\s+/).find((token) => token.startsWith("workspace=")))
            .find(Boolean)
            ?.slice("workspace=".length),
        60_000,
        "Workspace ID を取得できません",
      );

      const fragmentOf = (inviteUrl) => `#/connect?${inviteUrl.split("?", 2)[1]}`;
      const pageUrl = `http://127.0.0.1:${pagePort}/harness.html${fragmentOf(invite)}`;
      const tokenOf = (inviteUrl) =>
        new URL(inviteUrl.replace("snowfairy://connect", "http://localhost")).searchParams.get("token");

      const page = await browser.newPage();
      const pageErrors = [];
      page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`));
      page.on("console", (message) => {
        if (message.type() === "error") pageErrors.push(`console: ${message.text()}`);
      });
      await page.goto(pageUrl);
      const connect = () =>
        page.evaluate(
          async ({ clientId, workspace, token }) => {
            for (let attempt = 0; attempt < 200 && !window.__e2e?.ready; attempt++) {
              await new Promise((resolve) => setTimeout(resolve, 100));
            }
            if (!window.__e2e?.ready) throw new Error("wasm が初期化されません");
            const { WebSession } = window.__e2e.bindings;
            const session = await WebSession.connect(location.href, clientId, workspace, token, null);
            window.__session = session;
            return session.stateJson();
          },
          { clientId: randomUUID(), workspace: workspaceId, token: tokenOf(invite) },
        );
      await connect();

      const requestJson = (body) =>
        page.evaluate(async (json) => {
          const response = JSON.parse(await window.__session.requestJson(JSON.stringify(json)));
          if (response.type === "error") throw new Error(`wire error: ${JSON.stringify(response)}`);
          return response;
        }, body);

      // 一覧にモック拡張のパネルが載り、初期状態を持つ。
      const listed = await requestJson({ type: "host.v2panels.list", payload: {} });
      assert.equal(listed.type, "host.v2panels.list");
      assert.equal(listed.payload.panels.length, 1);
      const [entry] = listed.payload.panels;
      assert.equal(entry.extension_id, "dev.example.echo");
      const text = JSON.stringify(entry.panel);
      assert.ok(text.includes("dev.example.echo.ui.run"));
      assert.ok(text.includes("dev.example.echo.ui.wipe"));
      const jobs = entry.state.values.jobs;
      assert.equal(jobs.type, "items");
      assert.equal(jobs.value[0].values.title.value, "nightly backup");

      // 描画器の HTML をページへ載せ、実際のクリックで操作する。
      const html = renderPanels([
        { extension_id: entry.extension_id, panel: entry.panel, state: entry.state },
      ]);
      assert.ok(html.includes('data-action="dev.example.echo.ui.run"'));
      // ページ側の配線は `mountPanel` と同じ data 属性契約に従う。
      await page.evaluate((markup) => {
        document.body.innerHTML = `<div id="v2-root">${markup}</div><div id="v2-actions"></div>`;
        document.getElementById("v2-root").addEventListener("click", (event) => {
          const button = event.target.closest("[data-action]");
          if (!button) return;
          const record = document.createElement("div");
          record.className = "v2-action";
          record.dataset.action = button.dataset.action;
          record.dataset.node = button.dataset.node;
          record.dataset.item = button.dataset.item ?? "";
          document.getElementById("v2-actions").append(record);
        });
      }, html);
      await page.click('button[data-action="dev.example.echo.ui.run"]:not([data-item])');
      const clicked = await page.evaluate(() =>
        [...document.querySelectorAll(".v2-action")].map((element) => ({
          action: element.dataset.action,
          node: element.dataset.node,
          item: element.dataset.item,
        })),
      );
      assert.deepEqual(clicked, [
        {
          action: "dev.example.echo.ui.run",
          node: "dev.example.echo.run",
          item: "",
        },
      ]);

      // 書き込み操作はそのまま通り、破壊的操作は確認を挟む。
      const run = await requestJson({
        type: "host.v2panels.action",
        payload: {
          extension_id: "dev.example.echo",
          action: "dev.example.echo.ui.run",
          node: "dev.example.echo.run",
          confirmed: false,
        },
      });
      assert.equal(run.payload.needs_confirmation, false);
      assert.equal(run.payload.result.ok, true);

      const wipe = await requestJson({
        type: "host.v2panels.action",
        payload: {
          extension_id: "dev.example.echo",
          action: "dev.example.echo.ui.wipe",
          node: "dev.example.echo.wipe",
          confirmed: false,
        },
      });
      assert.equal(wipe.payload.needs_confirmation, true);
      assert.equal(wipe.payload.result, undefined);

      const confirmed = await requestJson({
        type: "host.v2panels.action",
        payload: {
          extension_id: "dev.example.echo",
          action: "dev.example.echo.ui.wipe",
          node: "dev.example.echo.wipe",
          confirmed: true,
        },
      });
      assert.equal(confirmed.payload.needs_confirmation, false);
      assert.equal(confirmed.payload.result.ok, true);

      assert.deepEqual(pageErrors, [], `ページエラーが出ました: ${pageErrors.join("; ")}`);
    } finally {
      await browser.close().catch(() => {});
      if (!running.host.killed) running.host.kill();
      await new Promise((resolve) => server.close(resolve));
      let cleaned = false;
      for (let attempt = 0; attempt < 10 && !cleaned; attempt++) {
        try {
          rmSync(temp, { recursive: true, force: true });
          cleaned = true;
        } catch {
          await new Promise((resolve) => setTimeout(resolve, 500));
        }
      }
      if (!cleaned) {
        console.warn(`E2E の作業ディレクトリを削除できませんでした: ${temp}`);
      }
    }
  },
);
