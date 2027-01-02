"""変更 path から実行すべき検証スイートを決める。

crate 配下の通常ファイルは workspace の Cargo.toml（crate 名・path 依存）と
`tools/ci/verification.py` のスコープ表から導出する。手書きの path 規則は
「crate に当てはまらないファイル」と「identity 検査など明示的な追加」だけ。
どの規則にも当たらない path は安全側に倒して全スイートを実行する。
"""

from __future__ import annotations

import fnmatch
import subprocess

from tools.ci.model import ROOT
from tools.ci.routes import ORDER, ROUTES
from tools.ci.verification import SCOPE_PACKAGES, affected_suites
from tools.ci.workspace import WORKSPACE

ALL_JOBS = frozenset(ROUTES)

RUST_SUITES = frozenset(
    key
    for key in ROUTES
    if ROUTES[key].rust and key not in {"repository", "dev_commands"}
)

# 完全一致・前方一致に加え、`*` があるパターンは glob として扱う。
def matches(path: str, pattern: str) -> bool:
    if "*" in pattern or "?" in pattern:
        return fnmatch.fnmatchcase(path, pattern)
    return path == pattern or (pattern.endswith(("/", "-")) and path.startswith(pattern))


# ここに一致した path は、下の crate 導出より優先してこの集合になる。
OVERRIDE_RULES: list[tuple[tuple[str, ...], set[str]]] = [
    (("tools/ci/", ".github/workflows/", "tools/check.py", "tools/test_check.py"), set(ALL_JOBS)),
    (
        (
            "tools/stop_dev_host.ps1",
            "tools/test_dev_commands.py",
            "tools/test_dev_session.py",
            "tools/dev-session/",
            ".run/",
        ),
        {"repository", "dev_commands"},
    ),
    # ドキュメントだけの変更は repository の検査に落とす。
    (("crates/*/README.md",), {"repository"}),
    # Desktop / Host / Web の表示名は app-identity のテスト（sf-protocol）でも読む。
    (("crates/sf-app-desktop/Dioxus.toml", "crates/sf-app-desktop/Cargo.toml"), {"desktop", "rust_core"}),
    (("crates/sf-host/bundled/",), {"repository", "rust_core", "host", "desktop", "web", "extensions"}),
    (("crates/sf-host/Cargo.toml",), {"host", "desktop", "rust_core"}),
    (("crates/sf-host/src/lib.rs", "crates/sf-host/src/adapter/client/", "crates/sf-host/src/adapter/profile/"), {"host", "desktop"}),
    (("crates/sf-host/",), {"host"}),
    (("crates/sf-app-web-wasm/src/adapter/prototype/mod.rs",), {"web", "desktop", "rust_core"}),
    (("crates/sf-app-desktop/tests/environment_worktrees.rs",), {"desktop"}),
    (("crates/sf-app-desktop/",), {"desktop"}),
    (("web/index.html", "web/src/main.ts"), {"web", "rust_core"}),
    (("web/",), {"web"}),
    # Extensions の fixture と packaging は repository も検査する。
    (("tests/fixtures/",), {"repository", "extensions"}),
    (("tools/extensions/",), {"repository", "rust_core", "host", "extensions"}),
    # Desktop が patch する GPUI は desktop で検証する。
    (("vendor/gpui/", "tools/patches/gpui-"), {"desktop"}),
    (("tools/release/trusted-keys.json",), {"repository", "desktop"}),
    (("tools/release/", "tools/", "docs/", ".agents/"), {"repository"}),
    (("assets/locales/",), {"repository", "rust_core", "desktop"}),
    # Cargo 設定は全 Rust スイートに影響し得る。
    (("Cargo.toml", "Cargo.lock"), set(RUST_SUITES) | {"repository"}),
    ((".cargo/",), set(RUST_SUITES) | {"repository", "dev_commands"}),
]


def _crate_suites(path: str) -> set[str] | None:
    """`crates/<dir>/...` を workspace の crate に解決し、影響スイートを返す。"""
    if not path.startswith("crates/"):
        return None
    parts = path.split("/")
    if len(parts) < 2:
        return None
    directory = f"crates/{parts[1]}"
    for name, crate in WORKSPACE.items():
        if crate.directory == directory:
            return affected_suites(name)
    return None


def suites_for_path(path: str) -> set[str] | None:
    """1 path に対する検証スイート。None は「未知 path」を表す。"""
    for patterns, routes in OVERRIDE_RULES:
        if any(matches(path, pattern) for pattern in patterns):
            return set(routes)
    return _crate_suites(path)


def jobs_for_paths(paths: list[str]) -> set[str]:
    """変更された path から実行すべきスイートの集合を返す。"""
    if not paths:
        return set()
    jobs: set[str] = set()
    for path in paths:
        suites = suites_for_path(path)
        if suites is None:
            return set(ALL_JOBS)
        jobs.update(suites)
    return jobs


def _git(*args: str) -> str | None:
    """git を実行して標準出力を返す。失敗したら None。"""
    try:
        return subprocess.check_output(
            ["git", *args],
            cwd=ROOT,
            text=True,
            encoding="utf-8",
            stderr=subprocess.DEVNULL,
        )
    except (subprocess.CalledProcessError, FileNotFoundError):
        return None


def _lines(output: str) -> list[str]:
    return [line for line in output.strip().splitlines() if line]


def pr_paths(base_ref: str) -> list[str] | None:
    """PR が base から持ち込む変更（three-dot）。解決できなければ None。"""
    output = _git("diff", "--no-renames", "--name-only", "--relative", f"{base_ref}...HEAD")
    return None if output is None else _lines(output)


def worktree_paths() -> list[str] | None:
    """まだコミットしていない変更（staged + unstaged + untracked）。"""
    tracked = _git("diff", "--no-renames", "--name-only", "--relative", "HEAD")
    untracked = _git("ls-files", "--others", "--exclude-standard")
    if tracked is None or untracked is None:
        return None
    return sorted(set(_lines(tracked)) | set(_lines(untracked)))


def changed_paths(base_ref: str = "origin/develop", include_worktree: bool = True) -> list[str] | None:
    """変更された path のリスト。base が解決できなければ None（全スイート）。"""
    committed = pr_paths(base_ref)
    if committed is None:
        return None
    if not include_worktree:
        return committed
    pending = worktree_paths()
    if pending is None:
        return committed
    return sorted(set(committed) | set(pending))


# 既存の呼び出し・テスト用に、override 規則を PATH_RULES としても公開する。
PATH_RULES = list(OVERRIDE_RULES)
