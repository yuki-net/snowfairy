// v2 宣言パネルの Web 描画器の単体検証。DOM は使わず HTML 文字列で確かめる。

import { strict as assert } from "node:assert";
import { test } from "node:test";
import {
  escapeHtml,
  renderPanel,
  renderPanels,
  resolveItems,
  resolveText,
} from "../src/v2-panels.ts";

const root = {
  id: "dev.example.ui.root",
  kind: "column",
  children: [
    {
      id: "dev.example.ui.run",
      kind: "button",
      label: { source: "literal", value: { type: "text", value: "Run" } },
      action: "dev.example.ui.run",
    },
    {
      id: "dev.example.ui.jobs",
      kind: "list",
      items: { source: "state", key: "jobs" },
      item: {
        id: "dev.example.ui.row",
        kind: "button",
        label: { source: "item", key: "title" },
        action: "dev.example.ui.run",
      },
    },
  ],
};

const state = {
  values: {
    name: { type: "text", value: "" },
    jobs: {
      type: "items",
      value: [{ key: "job-1", values: { title: { type: "text", value: "nightly backup" } } }],
    },
  },
};

test("ボタンと一覧は名前空間付きの操作として描画される", () => {
  const html = renderPanel({ schema: 1, root }, state);
  assert.ok(html.includes('data-action="dev.example.ui.run"'));
  assert.ok(html.includes('data-node="dev.example.ui.run"'));
  // 一覧の行はボタンの data-item で特定する。
  assert.ok(html.includes('data-item="job-1"'));
  assert.ok(html.includes("nightly backup"));
  // 予約名前空間の混入は無い。
  assert.ok(!html.includes("sf."));
});

test("存在しない束縛は空文字に倒し、HTML を逃がす", () => {
  assert.equal(resolveText({ source: "state", key: "missing" }, { values: {} }), "");
  assert.deepEqual(resolveItems({ source: "state", key: "missing" }, { values: {} }), []);
  assert.equal(escapeHtml('<a href="x">&'), "&lt;a href=&quot;x&quot;&gt;&amp;");
});

test("拡張ごとの section に分けて描画する", () => {
  const html = renderPanels([
    { extension_id: "dev.example.ui", panel: { schema: 1, root }, state },
  ]);
  assert.ok(html.includes('data-extension="dev.example.ui"'));
  assert.ok(html.includes("dev.example.ui.run"));
});
