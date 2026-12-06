"""route の集約。ここは「どの route がどの順で走るか」だけを持つ。

各 route の検証内容は `tools/ci/routes/<key>.py` が 1 route 1 ファイルで
持ち、どの変更 path でどの route を走らせるかは route 同士の関係なので
`tools/ci/paths.py` が 1 箇所で持つ。
"""

import sys

from tools.ci.model import OS_LABELS, RUNNERS, Route
from tools.ci.routes import (
    desktop,
    dev_commands,
    dylint,
    extensions,
    format as format_route,
    git_extensions,
    host,
    lint,
    repository,
    rust_core,
    sites_docs,
    web,
)

# 実行順。matrix の並び順もここに従う。
ORDER = (
    "repository",
    "format",
    "lint",
    "dylint",
    "dev_commands",
    "rust_core",
    "host",
    "extensions",
    "git_extensions",
    "desktop",
    "web",
    "sites_docs",
)

ROUTES: dict[str, Route] = {
    module.ROUTE.key: module.ROUTE
    for module in (
        repository,
        format_route,
        lint,
        dylint,
        dev_commands,
        rust_core,
        host,
        extensions,
        git_extensions,
        desktop,
        web,
        sites_docs,
    )
}


def validate(routes: dict[str, Route]) -> None:
    """`runs_on` が実際に runner を持つ OS だけを指しているか検査する。

    ここを素通りさせると、matrix を作るときに `RUNNERS[os_name]` で
    KeyError になり、原因が分からないまま plan が落ちる。

    rust-cache のキーも同じ場所で検査する。保存者が 2 route 居ると片方の保存が
    黙って捨てられ、0 route ならキーは永久に空のままで、どちらもエラーに
    ならないまま重い route が毎回 cold ビルドになる。
    """
    writers: dict[tuple[str, str], str] = {}
    for route in routes.values():
        if not route.runs_on:
            raise ValueError(f"{route.key}: runs_on を空にしない")
        unknown = [os_name for os_name in route.runs_on if os_name not in RUNNERS]
        if unknown:
            raise ValueError(
                f"{route.key}: unknown OS {', '.join(unknown)} "
                f"(expected {', '.join(RUNNERS)})"
            )
        if route.cache_save_os and not route.cache:
            raise ValueError(f"{route.key}: cache 無しで cache_save_os を指定しない")
        for os_name in route.cache_save_os:
            if os_name not in route.runs_on:
                raise ValueError(
                    f"{route.key}: cache_save_os の {os_name} は runs_on に無い"
                )
            slot = (os_name, route.cache_key)
            if slot in writers:
                raise ValueError(
                    f"{route.key}: {os_name} のキー rust-{os_name}{route.cache_key} を "
                    f"{writers[slot]} も保存する（保存者は 1 route だけ）"
                )
            writers[slot] = route.key
    for route in routes.values():
        for os_name in route.runs_on:
            if route.cache and (os_name, route.cache_key) not in writers:
                raise ValueError(
                    f"{route.key}: {os_name} のキー rust-{os_name}{route.cache_key} を "
                    "保存する route が無い"
                )


validate(ROUTES)


def route_for(key: str) -> Route:
    try:
        return ROUTES[key]
    except KeyError:
        print(f"unknown route: {key}\nknown routes: {', '.join(ORDER)}", file=sys.stderr)
        raise SystemExit(2) from None


def job_name(route: Route, os_name: str) -> str:
    """GitHub の job 名。`name` に OS を混ぜず、ここで組み立てる。

    複数 OS で走る route も OS を後ろに足して区別する
    （`Rust Core / Windows`）。
    """
    return " / ".join([route.name, OS_LABELS[os_name]])
