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

test("split は子を方向付きで描画する", () => {
  const html = renderPanel(
    {
      schema: 1,
      root: {
        id: "dev.example.ui.root",
        kind: "split",
        direction: "horizontal",
        children: [
          {
            id: "dev.example.ui.left",
            kind: "text",
            value: { source: "literal", value: { type: "text", value: "left" } },
          },
          {
            id: "dev.example.ui.right",
            kind: "text",
            value: { source: "literal", value: { type: "text", value: "right" } },
          },
        ],
      },
    },
    state,
  );
  assert.ok(html.includes("v2-row"));
  assert.ok(html.includes("left"));
  assert.ok(html.includes("right"));
});

test("tree は行の深さで字下げし、行の束縛は現在の行で解決する", () => {
  const html = renderPanel(
    {
      schema: 1,
      root: {
        id: "dev.example.ui.tree",
        kind: "tree",
        indent: 10,
        items: { source: "state", key: "nodes" },
        item: {
          id: "dev.example.ui.node",
          kind: "column",
          children: [
            {
              id: "dev.example.ui.label",
              kind: "text",
              value: { source: "item", key: "title" },
            },
            {
              id: "dev.example.ui.shown",
              kind: "text",
              visible: { source: "item", key: "show" },
              value: { source: "literal", value: { type: "text", value: "shown" } },
            },
          ],
        },
      },
    },
    {
      values: {
        nodes: {
          type: "items",
          value: [
            {
              key: "a",
              values: {
                title: { type: "text", value: "root" },
                show: { type: "bool", value: true },
                depth: { type: "number", value: 1 },
              },
            },
            {
              key: "b",
              values: {
                title: { type: "text", value: "child" },
                show: { type: "bool", value: false },
                depth: { type: "number", value: 2 },
              },
            },
          ],
        },
      },
    },
  );
  assert.ok(html.includes("padding-left:10px"));
  assert.ok(html.includes("padding-left:20px"));
  // visible は行の値で解決する。show=false の行の本文は出ない。
  assert.equal(html.split(">shown<").length - 1, 1);
});

test("入力欄は行のキーを保ち、行ごとに値を分ける", () => {
  const html = renderPanel(
    {
      schema: 1,
      root: {
        id: "dev.example.ui.root",
        kind: "list",
        items: { source: "state", key: "rows" },
        item: {
          id: "dev.example.ui.name",
          kind: "input",
          value: { source: "item", key: "name" },
          action: "dev.example.ui.rename",
        },
      },
    },
    {
      values: {
        rows: {
          type: "items",
          value: [
            { key: "a", values: { name: { type: "text", value: "alice" } } },
            { key: "b", values: { name: { type: "text", value: "bob" } } },
          ],
        },
      },
    },
  );
  assert.ok(html.includes('data-item="a"'));
  assert.ok(html.includes('data-item="b"'));
  assert.ok(html.includes('value="alice"'));
  assert.ok(html.includes('value="bob"'));
});
