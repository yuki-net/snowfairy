"""変更 path から実行すべき検証スイートと実行 job の matrix を決める。

検証スイートは「何を保証するか」、実行プロファイルは「どうコンパイル・実行するか」。
同じプロファイルのスイートは 1 job にまとめ、1 つの target dir を共有する。
"""

import argparse
import json
import sys
from pathlib import Path

from tools.ci.console import configure
from tools.ci.model import ROOT, RUNNERS, local_os, requirements
from tools.ci.paths import ALL_JOBS, changed_paths, jobs_for_paths, worktree_paths
from tools.ci.profiles import PROFILES, check_order, profile_for, profile_name
from tools.ci.routes import ORDER, ROUTES, route_for

DEFAULT_BASE = "origin/develop"


def route_keys(paths: list[str] | None) -> list[str]:
    """変更 path から実行すべきスイート key を ORDER 順で返す。

    Rust のコードが変わるなら、対象スイートに加えて `format`・`lint`・`dylint`
    を足す（整形・静的検査は全体に掛けるものなので、path 規則に書かない）。

    paths が None（base が見つからない）場合は全スイートを返す。
    """
    selected = ALL_JOBS if paths is None else jobs_for_paths(paths)
    # repository の rust は `cargo metadata` のためだけ。workspace の
    # format / lint / dylint を自動で足す対象ではない。
    if any(ROUTES[key].rust and key != "repository" for key in selected):
        selected = selected | {"format", "lint", "dylint"}
    return [key for key in ORDER if key in selected]


def _single_nonempty(values, field: str, profile_key: str) -> str:
    found = {value for value in values if value}
    if len(found) > 1:
        raise ValueError(
            f"{profile_key}: 1 job に異なる {field} を混ぜない ({', '.join(sorted(found))})"
        )
    return next(iter(found), "")


def _joined_unique(values) -> str:
    items = [part.strip() for value in values for part in value.split(",") if part.strip()]
    return ", ".join(sorted(set(items)))


def entry_for_job(profile, checks: list[str], os_name: str) -> dict:
    """プロファイル × OS の 1 job 分の matrix エントリ。"""
    routes = [route_for(key) for key in check_order(checks)]
    profile_key = profile.key
    toolchains = {route.toolchain for route in routes}
    if len(toolchains) != 1:
        raise ValueError(f"{profile_key}: toolchain が揃っていない")
    steps = sum(
        len(route.steps) + len(route.platform_steps.get(os_name, ()))
        for route in routes
    )
    return {
        "job": profile_key,
        "name": profile_name(profile, os_name),
        "os": os_name,
        "runner": RUNNERS[os_name],
        "timeout": profile.timeout_minutes,
        "steps": steps,
        "checks": [route.key for route in routes],
        "checkout_depth": 0 if any(route.checkout_depth == 0 for route in routes) else 1,
        "toolchain": next(iter(toolchains)),
        "python": _single_nonempty((route.python for route in routes), "python", profile_key),
        "node": _single_nonempty((route.node for route in routes), "node", profile_key),
        "node_cache": _single_nonempty((route.node_cache for route in routes), "node_cache", profile_key),
        "node_cache_path": _single_nonempty((route.node_cache_path for route in routes), "node_cache_path", profile_key),
        "rust": any(route.rust for route in routes),
        "rust_components": _joined_unique(route.rust_components for route in routes),
        "rust_targets": _joined_unique(route.rust_targets for route in routes),
        "wasm_bindgen": _single_nonempty((route.wasm_bindgen for route in routes), "wasm_bindgen", profile_key),
        "dylint": _single_nonempty((route.dylint for route in routes), "dylint", profile_key),
        "cache": profile.cache,
        "cache_key": profile.cache_key,
        "cache_save": os_name in profile.cache_save_os,
        "cache_workspace_crates": profile.cache_workspace_crates,
    }


def matrix(keys: list[str], only_os: str | None = None, prefer_os: str | None = None) -> list[dict]:
    """GitHub Actions の matrix に渡す配列。1 エントリ = 実行プロファイル × OS。"""
    grouped: dict[tuple[str, str], list[str]] = {}
    for key in keys:
        route = route_for(key)
        if prefer_os is not None and prefer_os in route.runs_on and not route.always_all_os:
            os_names = (prefer_os,)
        else:
            os_names = tuple(
                os_name
                for os_name in route.runs_on
                if only_os is None or os_name == only_os
            )
        profile = profile_for(key)
        for os_name in os_names:
            grouped.setdefault((profile.key, os_name), []).append(key)
    entries = []
    for profile in PROFILES:
        for os_name in RUNNERS:
            checks = grouped.get((profile.key, os_name))
            if checks:
                entries.append(entry_for_job(profile, checks, os_name))
    return entries


def local_entries(keys: list[str]) -> list[dict]:
    """手元の OS で走らせる job の一覧。手元は 1 台なので OS は local_os()。"""
    os_name = local_os()
    grouped: dict[str, list[str]] = {}
    for key in keys:
        grouped.setdefault(profile_for(key).key, []).append(key)
    entries = []
    for profile in PROFILES:
        checks = grouped.get(profile.key)
        if checks:
            entries.append(entry_for_job(profile, checks, os_name))
    return entries


def select_paths(args) -> tuple[str, list[str] | None]:
    """どの範囲を見るかを決める。

    - `--full`: 全部（paths は None）
    - `--worktree`: 未コミットの変更だけ
    - 既定: PR の差分（three-dot）と未コミットの変更の和
    """
    if args.full:
        return "full", None
    if args.worktree:
        return "worktree", worktree_paths()
    return f"{args.base}...HEAD + worktree", changed_paths(args.base)


def main() -> int:
    configure()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", default=DEFAULT_BASE, help="diff の基準 ref")
    parser.add_argument("--github-matrix", action="store_true", help="matrix の JSON を stdout に出す")
    parser.add_argument("--selected", action="store_true", help="実行すべき route key の JSON を stdout に出す")
    parser.add_argument("--count", action="store_true", help="実行すべき route 数を stdout に出す")
    parser.add_argument(
        "--github-outputs",
        action="store_true",
        help="GITHUB_OUTPUT へ書く selected/matrix/count を 1 つの JSON で出す",
    )
    parser.add_argument("--write-paths", help="変更 path の JSON（null は全スイート）をファイルへ書く")
    parser.add_argument("--reason", action="store_true", help="判定理由を stderr に出す")
    parser.add_argument("--list", action="store_true", help="全 route と前提を表示する")
    parser.add_argument(
        "--full",
        "--no-diff",
        dest="full",
        action="store_true",
        help="差分を取らずに全 route を対象にする",
    )
    parser.add_argument(
        "--worktree",
        action="store_true",
        help="コミット済みの差分を無視し、未コミットの変更だけを対象にする",
    )
    parser.add_argument(
        "--only-os",
        choices=("linux", "windows"),
        help="指定した OS で走る matrix エントリだけを出す（runner の切り替え用）",
    )
    parser.add_argument(
        "--prefer-os",
        choices=("linux", "windows"),
        help="route が対応しているならその OS だけにする。Linux 実装が無い route は元の OS のまま",
    )
    args = parser.parse_args()

    if args.list:
        for key in ORDER:
            route = route_for(key)
            print(
                f"{key:12} {route.name:16} runs_on={','.join(route.runs_on):18} "
                f"requires={','.join(requirements(route)) or '-'}"
            )
        return 0

    scope, paths = select_paths(args)
    if args.write_paths:
        destination = Path(args.write_paths)
        if not destination.is_absolute():
            destination = ROOT / destination
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(json.dumps(paths, ensure_ascii=False), encoding="utf-8")
    keys = route_keys(paths)
    entries = matrix(keys, args.only_os, args.prefer_os)
    if args.reason:
        if paths is None:
            detail = "no diff (full run)"
        else:
            detail = f"{len(paths)} changed path(s)"
        suffix = f"; {len(entries)} job(s) on {args.only_os}" if args.only_os else ""
        print(f"{scope}: {detail} select {len(keys)} route(s){suffix}", file=sys.stderr)

    if args.github_outputs:
        print(f"selected={json.dumps(keys)}")
        print(f"matrix={json.dumps(entries)}")
        print(f"count={len(keys)}")
    elif args.github_matrix:
        print(json.dumps(entries))
    elif args.selected:
        print(json.dumps(keys))
    elif args.count:
        print(len(keys))
    else:
        print("\n".join(keys))
    return 0


if __name__ == "__main__":
    sys.exit(main())
