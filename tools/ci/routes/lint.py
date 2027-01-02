"""Lint route: sf-lint-cli と clippy を OS ごとに 1 回だけ走らせる。

clippy は `RUSTC_WRAPPER` が変わるためほぼフル再コンパイルになる。領域ごとに
分けると同じ依存を何度もコンパイルするので、OS 単位でまとめる。

`-D warnings` は使わない。警告でクレートを失敗させると、そのクレートに依存する
クレートの診断が出なくなるため。JSON で診断を集め、`diagnostics.py` が注釈と
サマリに変換し、1 件でもあれば step を失敗させる（collect-then-fail）。

- Linux: desktop（GPUI）を含まない rust_core スコープに絞る
- Windows: workspace 全体（host / desktop / launcher を含む）
"""

import sys

from tools.ci.model import Route, Step
from tools.ci.verification import scope_args

BACKEND_SCOPE = ["--all-targets", *scope_args("rust_core")]

ROUTE = Route(
    key="lint",
    name="Lint",
    runs_on=("linux", "windows"),
    timeout_minutes=45,
    rust=True,
    rust_components="clippy",
    continue_on_failure=True,
    steps=(
        Step("Run sf-lint-cli", [sys.executable, "-m", "tools.ci.sf_lints"]),
        Step(
            "Lint backend",
            [
                "cargo", "clippy", "--locked", *BACKEND_SCOPE,
                "--message-format=json", "--keep-going",
            ],
            requires=("posix",),
            json_diagnostics=True,
        ),
        Step(
            "Lint all crates",
            [
                "cargo", "clippy", "--locked", "--workspace", "--all-targets",
                "--message-format=json", "--keep-going",
            ],
            requires=("windows",),
            json_diagnostics=True,
        ),
    ),
)
