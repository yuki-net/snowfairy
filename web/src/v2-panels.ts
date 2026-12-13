// v2 拡張の宣言 UI（PanelUi）の Web 描画器。
//
// 描画は HTML 文字列の組み立てと DOM への載せ替えだけを行い、状態の解決規則は
// Desktop の描画器（client/ui-kit panel_ui）と同じにする。`UiBinding` の参照先は
// `state`（パネル全体）と `item`（描画中のリスト項目）で、値は `UiValue` の形で運ぶ。
//
// 大量ノードの仮想化は持たない。行リストは件数を絞って供給する前提で、描画側でも
// 上限（Desktop と同じ 4096 ノード / 256 行）で切り捨てる。

export const MAX_PANEL_NODES = 4096;
export const MAX_PANEL_ROWS = 256;

export type UiValue =
  | { type: "text"; value: string }
  | { type: "bool"; value: boolean }
  | { type: "number"; value: number }
  | { type: "items"; value: Array<{ key: string; values: Record<string, UiValue> }> };

export type UiBinding =
  | { source: "literal"; value: UiValue }
  | { source: "state"; key: string }
  | { source: "item"; key: string };

export interface UiNode {
  id: string;
  visible?: UiBinding;
  kind: string;
  [field: string]: unknown;
}

export interface PanelUi {
  schema: number;
  root: UiNode;
}

export type UiState = { values?: Record<string, UiValue> };

export interface PanelAction {
  action: string;
  node: string;
  item?: string;
  value?: string;
}

export function resolveValue(
  binding: UiBinding,
  state: UiState,
  item?: Record<string, UiValue>,
): UiValue | undefined {
  if (binding.source === "literal") return binding.value;
  if (binding.source === "state") return state.values?.[binding.key];
  if (binding.source === "item") return item?.[binding.key];
  return undefined;
}

export function resolveText(
  binding: UiBinding,
  state: UiState,
  item?: Record<string, UiValue>,
): string {
  const value = resolveValue(binding, state, item);
  return value?.type === "text" ? value.value : "";
}

export function resolveBool(
  binding: UiBinding,
  state: UiState,
  item?: Record<string, UiValue>,
): boolean {
  const value = resolveValue(binding, state, item);
  return value?.type === "bool" ? value.value : false;
}

export function resolveItems(
  binding: UiBinding,
  state: UiState,
  item?: Record<string, UiValue>,
): Array<{ key: string; values: Record<string, UiValue> }> {
  const value = resolveValue(binding, state, item);
  if (value?.type !== "items") return [];
  return value.value.slice(0, MAX_PANEL_ROWS);
}

export function escapeHtml(text: string): string {
  return text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function visible(
  binding: UiBinding | undefined,
  state: UiState,
  item?: Record<string, UiValue>,
): boolean {
  if (binding === undefined) return true;
  return resolveBool(binding, state, item);
}

class Renderer {
  private count = 0;

  render(
    node: UiNode,
    state: UiState,
    item?: Record<string, UiValue>,
    itemKey?: string,
  ): string {
    if (this.count >= MAX_PANEL_NODES) return "";
    this.count += 1;
    if (!visible(node.visible, state, item)) return "";
    const kind = node.kind;
    switch (kind) {
      case "column":
      case "row":
      case "form":
        return this.container(kind, node, state, item, itemKey);
      case "text": {
        const value = node.value as UiBinding;
        return `<div class="v2-text" data-node="${escapeHtml(node.id)}">${escapeHtml(resolveText(value, state, item))}</div>`;
      }
      case "button": {
        const label = resolveText(node.label as UiBinding, state, item);
        const primary = node.primary === true ? " primary" : "";
        const target = typeof node.item === "string" ? node.item : itemKey;
        const itemAttr =
          target !== undefined ? ` data-item="${escapeHtml(target)}"` : "";
        return `<button type="button" class="v2-button${primary}" data-action="${escapeHtml(node.action as string)}" data-node="${escapeHtml(node.id)}"${itemAttr}>${escapeHtml(label)}</button>`;
      }
      case "input": {
        const value = resolveText(node.value as UiBinding, state, item);
        const placeholder = node.placeholder
          ? escapeHtml(resolveText(node.placeholder as UiBinding, state, item))
          : "";
        const action = typeof node.action === "string" ? ` data-action="${escapeHtml(node.action)}"` : "";
        const itemAttr =
          itemKey !== undefined ? ` data-item="${escapeHtml(itemKey)}"` : "";
        return `<input class="v2-input" data-node="${escapeHtml(node.id)}" data-input-node="${escapeHtml(node.id)}" value="${escapeHtml(value)}" placeholder="${placeholder}"${itemAttr}${action}>`;
      }
      case "list":
      case "tree": {
        const rows = resolveItems(node.items as UiBinding, state, item);
        const template = node.item as UiNode;
        const indent = kind === "tree" ? Number(node.indent ?? 12) : 0;
        return `<div class="v2-list" data-node="${escapeHtml(node.id)}">${rows
          .map((row) => {
            const html = this.render(template, state, row.values, row.key);
            if (indent === 0) return html;
            const depth =
              row.values["depth"]?.type === "number" ? row.values["depth"].value : 0;
            return `<div style="padding-left:${indent * depth}px">${html}</div>`;
          })
          .join("")}</div>`;
      }
      case "split": {
        const children = Array.isArray(node.children)
          ? (node.children as Array<UiNode>)
          : [];
        const axis = node.direction === "horizontal" ? "row" : "column";
        return `<div class="v2-split v2-${axis}" data-node="${escapeHtml(node.id)}">${children
          .map((child) => this.render(child, state, item, itemKey))
          .join("")}</div>`;
      }
      case "scroll":
        return `<div class="v2-scroll" data-node="${escapeHtml(node.id)}">${this.render(node.child as UiNode, state, item, itemKey)}</div>`;
      case "separator":
        return `<hr class="v2-separator" data-node="${escapeHtml(node.id)}">`;
      default:
        return "";
    }
  }

  private container(
    kind: string,
    node: UiNode,
    state: UiState,
    item?: Record<string, UiValue>,
    itemKey?: string,
  ): string {
    const children = Array.isArray(node.children) ? (node.children as Array<UiNode>) : [];
    return `<div class="v2-${kind}" data-node="${escapeHtml(node.id)}">${children
      .map((child) => this.render(child, state, item, itemKey))
      .join("")}</div>`;
  }
}

export function renderPanel(panel: PanelUi, state: UiState): string {
  return new Renderer().render(panel.root, state);
}

export function renderPanels(
  panels: Array<{ extension_id: string; panel: PanelUi; state: UiState }>,
): string {
  return panels
    .map(
      (entry) =>
        `<section class="v2-panel" data-extension="${escapeHtml(entry.extension_id)}">` +
        `<h2 class="v2-panel-title">${escapeHtml(entry.extension_id)}</h2>` +
        renderPanel(entry.panel, entry.state) +
        `</section>`,
    )
    .join("");
}

/** 描画済み DOM から操作を取り出す。ボタンは data-action、入力は Enter 確定。 */
export function mountPanel(
  root: Element,
  onAction: (action: PanelAction) => void,
): () => void {
  const onClick = (event: Event) => {
    const target = event.target as HTMLElement | null;
    const button = target?.closest?.("button[data-action]") as HTMLElement | null;
    if (button === null || button === undefined) return;
    onAction({
      action: button.dataset["action"] ?? "",
      node: button.dataset["node"] ?? "",
      item: button.dataset["item"],
    });
  };
  const onKeyDown = (event: Event) => {
    const keyboard = event as KeyboardEvent;
    if (keyboard.key !== "Enter") return;
    const target = event.target as HTMLElement | null;
    if (target?.dataset?.["inputNode"] === undefined) return;
    const action = target.dataset["action"];
    if (action === undefined || action === "") return;
    onAction({
      action,
      node: target.dataset["node"] ?? "",
      item: target.dataset["item"],
      value: (target as HTMLInputElement).value,
    });
  };
  root.addEventListener("click", onClick);
  root.addEventListener("keydown", onKeyDown);
  return () => {
    root.removeEventListener("click", onClick);
    root.removeEventListener("keydown", onKeyDown);
  };
}
