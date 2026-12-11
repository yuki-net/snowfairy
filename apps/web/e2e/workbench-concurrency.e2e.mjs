//! WebSocket で繋いだ 2 つの実ブラウザーから同じ Workspace を同時操作し、
//! Workbench のリビジョン競合が自動収束すること（#620 / #623）を確かめる E2E。
//!
//! - 実 Host（snowfairy-host binary）と実ブラウザー（Chromium）を使う。
//!   UI の描画は介さず、検証用 API（WebSession）でパネル・タブ相当の表示変更を送る。
//! - Desktop はブラウザーで起動できないため、2 つ目の Web が同時接続側を担う。
//!   競合の仕組み（2 Writer + Host 正本）は Web / Desktop の区別が無い。
//! - 実行には Chromium と `cargo` / `wasm-bindgen` が要る。Chromium が無い環境では
//!   skip する（CI は platform step で事前に install するため、CI では必ず実行する）。
//!
//! 実行: `npm run test:e2e`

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
} from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { createServer } from "node:http";
import { fileURLToPath } from "node:url";
import { randomUUID } from "node:crypto";
import { chromium } from "playwright-core";

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");
const EXE = process.platform === "win32" ? ".exe" : "";
const HOST_BIN = join(REPO_ROOT, "target", "debug", `snowfairy-host${EXE}`);

function tabsView(tabs, showPanelControls) {
  return {
    layout: {
      version: 3,
      zones: [
        {
          position: "main",
          open: true,
          extent_ratio: 1.0,
          layout: null,
          panels: [
            {
              id: "panel",
              active_tab: null,
              tabs: tabs.map((id) => ({ kind: "document", id })),
              pinned_tabs: [],
              open: true,
            },
          ],
        },
      ],
      bottom_span_left: false,
      bottom_span_right: false,
    },
    show_panel_controls: showPanelControls,
  };
}

function tabIds(view) {
  return view?.layout?.zones?.[0]?.panels?.[0]?.tabs?.map((tab) => tab.id) ?? [];
}

function browserLaunchOptions() {
  const options = { headless: true };
  if (process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE) {
    options.executablePath = process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE;
  }
  // root で動く CI コンテナでは sandbox が使えないため外す。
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
    // ブラウザーが未導入の環境ではスキップする（CI は事前に install するため実行される）。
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

test(
  "2 つの Web が同時にパネル・タブ操作しても競合は自動収束する",
  { timeout: 600_000 },
  async (t) => {
    const temp = mkdtempSync(join(tmpdir(), "snowfairy-workbench-e2e-"));
    const workspaceDir = join(temp, "workspace");
    mkdirSync(workspaceDir, { recursive: true });
    writeFileSync(join(workspaceDir, "a.rs"), "fn a() {}\n");
    writeFileSync(join(workspaceDir, "b.rs"), "fn b() {}\n");
    const stateDir = join(temp, "state");
    mkdirSync(stateDir, { recursive: true });

    // Host binary を用意する（無ければビルドする）。
    if (!existsSync(HOST_BIN)) {
      const built = spawnSync("cargo", ["build", "--locked", "-p", "sf-host", "--bin", "snowfairy-host"], {
        cwd: REPO_ROOT,
        stdio: "inherit",
      });
      assert.equal(built.status, 0, "snowfairy-host をビルドできません");
    }
    assert.ok(existsSync(HOST_BIN), "snowfairy-host がありません");

    // wasm バインディングを temp へ作る。
    const bindingsDir = join(temp, "bindings");
    mkdirSync(bindingsDir, { recursive: true });
    const wasm = join(REPO_ROOT, "target", "wasm32-unknown-unknown", "web", "web.wasm");
    const built = spawnSync(
      "cargo",
      ["build", "--locked", "-p", "sf-app-web-wasm", "--target", "wasm32-unknown-unknown", "--profile", "web"],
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

    // harness と bindings を配信する。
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

    // Host を起動する。
    const inviteFile = join(temp, "invite1.txt");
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
      ],
      { stdio: ["pipe", "pipe", "inherit"] },
    );
    let output = "";
    const seenLines = new Set();
    host.stdout.on("data", (chunk) => {
      output += chunk.toString();
    });
    const takeInviteUrl = () => {
      for (const line of output.split("\n")) {
        const trimmed = line.trim();
        if (trimmed.startsWith("snowfairy://connect?") && !seenLines.has(trimmed)) {
          seenLines.add(trimmed);
          return trimmed;
        }
      }
      return null;
    };
    const takeValue = (key) => {
      for (const line of output.split("\n")) {
        for (const token of line.trim().split(/\s+/)) {
          if (token.startsWith(`${key}=`)) return token.slice(key.length + 1);
        }
      }
      return null;
    };
    const browser = await launchBrowser();
    if (!browser) {
      host.kill();
      await new Promise((resolve) => server.close(resolve));
      rmSync(temp, { recursive: true, force: true });
      t.skip("Chromium が見つからないため E2E をスキップします");
      return;
    }
    try {
      await waitFor(() => existsSync(inviteFile), 120_000, "招待 URL が発行されません");
      const invite1 = readFileSync(inviteFile, "utf-8").trim();
      assert.ok(invite1.startsWith("snowfairy://connect?"), "招待 URL の形式が不正です");
      const workspaceId = await waitFor(() => takeValue("workspace"), 60_000, "Workspace ID を取得できません");

      const fragmentOf = (invite) => `#/connect?${invite.split("?", 2)[1]}`;
      const pageUrlOf = (invite) => `http://127.0.0.1:${pagePort}/harness.html${fragmentOf(invite)}`;

      const connect = async (page, clientId, token, events) => {
        return page.evaluate(
          async ({ clientId, workspaceId, token, events }) => {
            for (let attempt = 0; attempt < 200 && !window.__e2e?.ready; attempt++) {
              await new Promise((resolve) => setTimeout(resolve, 100));
            }
            if (!window.__e2e?.ready) throw new Error("wasm が初期化されません");
            const { WebSession } = window.__e2e.bindings;
            const session = await WebSession.connect(location.href, clientId, workspaceId, token, null);
            if (events) {
              session.startEvents(() => {
                window.__changed = (window.__changed || 0) + 1;
              });
            }
            window.__session = session;
            return session.stateJson();
          },
          { clientId, workspaceId, token, events },
        );
      };
      const startEvents = (page) =>
        page.evaluate(() => {
          window.__session.startEvents(() => {
            window.__changed = (window.__changed || 0) + 1;
          });
        });
      const tokenOf = (invite) => new URL(invite.replace("snowfairy://connect", "http://localhost")).searchParams.get("token");

      // 2 つの Web を同時接続する（どちらも rev 0 の正本から始める）。
      const contextA = await browser.newContext();
      const contextB = await browser.newContext();
      const pageA = await contextA.newPage();
      const pageB = await contextB.newPage();
      const pageErrors = [];
      for (const page of [pageA, pageB]) {
        page.on("pageerror", (error) => pageErrors.push(`pageerror: ${error.message}`));
        page.on("console", (message) => {
          if (message.type() === "error") pageErrors.push(`console: ${message.text()}`);
        });
      }
      await pageA.goto(pageUrlOf(invite1));
      // A はイベント購読ありで接続する。B は競合を確定させるため、
      // A の変更通知を取り込む前に保存し、競合後に購読を始める。
      const stateA0 = JSON.parse(await connect(pageA, randomUUID(), tokenOf(invite1), true));
      assert.equal(stateA0.pending, false);
      assert.equal(stateA0.conflict, null);

      // 2 つ目の招待を Host の console から発行する（token は 1 回限り）。
      host.stdin.write("invite\n");
      const invite2 = await waitFor(takeInviteUrl, 60_000, "2 つ目の招待 URL を取得できません");
      await pageB.goto(pageUrlOf(invite2));
      const stateB0 = JSON.parse(await connect(pageB, randomUUID(), tokenOf(invite2), false));
      assert.equal(stateB0.pending, false);
      assert.equal(stateB0.conflict, null);

      // A がパネル・タブ操作（明示的変更）し、B が古い revision のまま操作して競合させる。
      const viewA = tabsView(["doc-a", "doc-b"], true);
      const viewB = tabsView(["doc-b", "doc-c"], false);
      const afterA = JSON.parse(await pageA.evaluate((view) => window.__session.saveJson(JSON.stringify(view)), viewA));
      assert.equal(afterA.pending, false);
      assert.equal(afterA.conflict, null);
      // B の送信は競合するが、例外ではなく自動収束の結果が返る。
      const afterB = JSON.parse(await pageB.evaluate((view) => window.__session.saveJson(JSON.stringify(view)), viewB));
      assert.equal(afterB.pending, false, "B に未確定値が残りました");
      assert.equal(afterB.conflict, null, "B が競合ロックに残りました");
      assert.equal(afterB.revision, afterA.revision + 1, "B の再送で revision が進みません");
      await startEvents(pageB);

      // A は workbench.changed を受け取り、最新へ追従できる（ライブ同期の継続）。
      await waitFor(
        async () => (await pageA.evaluate(() => window.__changed || 0)) >= 1,
        30_000,
        "A が workbench.changed を受け取りません",
      );
      const refreshedA = JSON.parse(await pageA.evaluate(() => window.__session.refreshJson()));
      assert.deepEqual(tabIds(refreshedA.view), ["doc-b", "doc-c"]);
      const refreshedB = JSON.parse(await pageB.evaluate(() => window.__session.refreshJson()));
      assert.equal(refreshedA.revision, refreshedB.revision, "両者が同じ revision に収束しません");
      assert.equal(refreshedB.pending, false);

      // 真の並行でも収束する（勝敗は問わず、等価性とロック残存だけを見る）。
      const viewC = tabsView(["doc-c", "doc-a"], true);
      const viewD = tabsView(["doc-a", "doc-d"], true);
      const [stateC, stateD] = await Promise.all([
        pageA.evaluate((view) => window.__session.saveJson(JSON.stringify(view)), viewC),
        pageB.evaluate((view) => window.__session.saveJson(JSON.stringify(view)), viewD),
      ]);
      for (const state of [JSON.parse(stateC), JSON.parse(stateD)]) {
        assert.equal(state.pending, false);
        assert.equal(state.conflict, null);
      }
      const finalA = JSON.parse(await pageA.evaluate(() => window.__session.refreshJson()));
      const finalB = JSON.parse(await pageB.evaluate(() => window.__session.refreshJson()));
      assert.equal(finalA.revision, finalB.revision, "並行操作後に収束しません");

      assert.deepEqual(pageErrors, [], `ページエラーが出ました: ${pageErrors.join("; ")}`);
    } finally {
      await browser.close().catch(() => {});
      if (!host.killed) host.kill();
      await new Promise((resolve) => {
        if (host.exitCode !== null || host.signalCode !== null) {
          resolve();
          return;
        }
        const timer = setTimeout(resolve, 5000);
        host.once("exit", () => {
          clearTimeout(timer);
          resolve();
        });
      });
      await new Promise((resolve) => server.close(resolve));
      // Windows では直後にファイルハンドルが残ることがあるため再試行する。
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
