"""検証スイートごとの crate スコープと、変更 crate から影響スイートを導く。

`tools/check.py` の cargo 引数、`lint.py` の backend scope、`paths.py` の
path → route はすべてここの表を正本にする。手書きの除外リストを増やさない。
"""

from __future__ import annotations

from tools.ci.workspace import WORKSPACE, dependents_of, workspace_packages

# そのスイートが実際にビルド・テストする workspace crate。依存 crate は
# `cargo` が自動でビルドするため、ここには明示的な対象だけを書く。
SCOPE_PACKAGES: dict[str, tuple[str, ...]] = {
    "rust_core": (
        "sf-app-core",
        "sf-app-launcher",
        "sf-client",
        "sf-extension-api",
        "sf-extension-worker",
        "sf-host-extension-runtime",
        "sf-host-extensions",
        "sf-host-platform",
        "sf-host-remote",
        "sf-host-runtime",
        "sf-host-web",
        "sf-mcp",
        "sf-protocol",
    ),
    # UI と Web の native テストは Desktop が持つ。app-web-wasm の native テストも
    # ここで走らせ、Rust Core に GPUI の依存を持ち込まない。
    "desktop": (
        "sf-app-desktop",
        "sf-app-launcher",
        "sf-app-shell",
        "sf-app-web-wasm",
        "sf-app-workbench",
        "sf-editor",
        "sf-files",
        "sf-terminal",
        "sf-ui-kit",
    ),
    "host": ("sf-host",),
    "extensions": (
        "sf-extension-worker",
        "sf-host-extension-runtime",
        "sf-host-platform",
    ),
    "web": ("sf-app-web-wasm", "sf-host-web"),
}


def scope_packages(surface: str) -> tuple[str, ...]:
    try:
        return SCOPE_PACKAGES[surface]
    except KeyError:
        raise SystemExit(
            f"unknown surface: {surface}\nknown surfaces: {', '.join(sorted(SCOPE_PACKAGES))}"
        ) from None


def scope_args(surface: str) -> list[str]:
    """cargo に渡す `-p <crate>` の列。"""
    args: list[str] = []
    for package in scope_packages(surface):
        args.extend(["-p", package])
    return args


def affected_suites(package: str) -> set[str]:
    """`package` の変更で検証すべきスイート。

    スイートの明示対象に `package` 自身が入るか、その対象 crate が
    `package` に（間接的に）依存していれば影響する。
    """
    affected = {package} | set(dependents_of(package))
    return {
        suite
        for suite, packages in SCOPE_PACKAGES.items()
        if any(package_name in affected for package_name in packages)
    }


def validate_scopes() -> None:
    """スコープ表の綴り間違いと、どのスイートにも属さない crate を落とす。"""
    known = set(workspace_packages())
    for surface, packages in SCOPE_PACKAGES.items():
        if not packages:
            raise ValueError(f"{surface}: package scope を空にしない")
        unknown = [name for name in packages if name not in known]
        if unknown:
            raise ValueError(f"{surface}: workspace に無い crate {', '.join(unknown)}")
        if len(set(packages)) != len(packages):
            raise ValueError(f"{surface}: package scope に重複がある")
    covered = {name for packages in SCOPE_PACKAGES.values() for name in packages}
    missing = sorted(known - covered)
    if missing:
        raise ValueError(
            "workspace の crate が検証スイートに割り当てられていない: "
            + ", ".join(missing)
        )


validate_scopes()
