"""Lint route: clippy を OS ごとに 1 回だけ走らせる。

clippy は `RUSTC_WRAPPER` が変わるためほぼフル再コンパイルになる。領域ごとに
分けると同じ依存を何度もコンパイルするので、OS 単位でまとめる。

`-D warnings` は使わない。警告でクレートを失敗させると、そのクレートに依存する
クレートの診断が出なくなるため。JSON で診断を集め、`diagnostics.py` が注釈と
サマリに変換し、1 件でもあれば step を失敗させる（collect-then-fail）。

- Linux: desktop（GPUI）はシステムライブラリが要るため backend に絞る
- Windows: workspace 全体（host / desktop / launcher を含む）
"""

from tools.ci.model import Route, Step

BACKEND_SCOPE = [
    "--workspace",
    "--all-targets",
    "--exclude",
    "sf-app",
    "--exclude",
    "sf-editor",
    "--exclude",
    "sf-files",
    "--exclude",
    "sf-terminal",
    "--exclude",
    "sf-app-launcher",
    "--exclude",
    "sf-host",
]

ROUTE = Route(
    key="lint",
    name="Lint",
    # 開発ブランチでは Windows のみで見る（手元の検証環境と OS を揃える）。
    # 本番ブランチや手動の full 実行では plan が全 OS を選ぶので、両 OS で検証する。
    runs_on=("linux", "windows"),
    timeout_minutes=45,
    rust=True,
    rust_components="clippy",
    # clippy の成果物は RUSTC_WRAPPER が違うため build / test の
    # fingerprint と噛み合わず、他 route は 1 つも再利用できない。復元は
    # cargo レジストリ（依存 crate の取得）に効くので残し、保存だけを譲る。
    cache=True,
    cache_key="-build",
    steps=(
        Step(
            "Run arch-checker",
            [
                "cargo", "run", "--locked",
                "--manifest-path", "tools/lints/Cargo.toml",
                "-p", "arch-checker", "--", "--root", ".",
            ],
        ),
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
