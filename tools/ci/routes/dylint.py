"""Dylint route: HIR が要る自作 lint を本体 workspace 全体に掛ける。

ルールの実装と UI テストは別リポジトリ `yuki-net/sf-lints`（公開）の `crates/sf-dylint`
（nightly と rustc-dev が要る）。本体は `tools/ci/sf_lints.py` が固定する tag を
`cargo dylint --git` で取り込み、`--all --workspace` で本体 workspace 全体を解析する。

本体 workspace 全体を解析するため、違反はルールを触っていない PR でも本体コードの
変更で出る。どの path で出るか予測できないので、`plan.py` が `format` / `lint` と
同じく Rust の変更で自動的に足す。

違反は既定で warn のままでは exit 0 になり、CI が緑のまま素通りする。
`DYLINT_RUSTFLAGS` で自作ルールだけを error に上げる（rustc 自身の警告を巻き込む
`-D warnings` は使わない）。
"""

import sys

from tools.ci.model import Route, Step
from tools.ci.sf_lints import REPOSITORY
from tools.ci.sf_lints import VERSION as VERSION_TAG

# ライブラリ（sf-lints）の取得元と固定 tag。版は sf-lint-cli と揃える。
LIBRARY_GIT = REPOSITORY
LIBRARY_TAG = VERSION_TAG
# リポジトリ内の dylint ライブラリの位置。
LIBRARY_PATTERN = "crates/sf-dylint"

# rustc driver の置き場。既定の `~/.dylint_drivers` は rust-cache に載らないため、
# target/ の内側に置いて route 単位のキャッシュで使い回す（無いと毎回 2 分前後
# ビルドし直す）。dylint はこの directory を自分で作らない。
DRIVER_PATH = "{root}/target/dylint-drivers"

# cargo-dylint / dylint-link の版。sf-lints の `dylint_linting` と揃えないと
# dylint が読み込みを拒否する。
VERSION = "6.4.0"

# sf-lints の `crates/sf-dylint/rust-toolchain.toml` の channel と揃える。
TOOLCHAIN = "nightly-2026-08-20"

# CI を落とすルール。sf-lints の `crates/sf-dylint/src/<rule>.rs`（file 名を kebab-case にした lint 名）と一致させる。
RULES = (
    "ui-thread-blocking-io",
    "stale-async-write",
    "ui-no-notify-in-render",
    "boundary-no-raw-rpc-in-view",
)

ROUTE = Route(
    key="dylint",
    name="Dylint",
    # 解析対象は本体 workspace 全体。Linux は desktop（GPUI）のシステム
    # ライブラリを持たず --workspace の check が通らないため Windows だけ。
    runs_on=("windows",),
    timeout_minutes=45,
    rust=True,
    toolchain=TOOLCHAIN,
    rust_components="llvm-tools, rustc-dev",
    dylint=VERSION,
    cache=True,
    # 成果物は独自 toolchain（nightly）の `target/dylint*` 配下にしか無く、
    # 他の route のキャッシュを復元しても当たらない。
    cache_key="-dylint",
    cache_save_os=("windows",),
    steps=(
        Step(
            "Prepare dylint driver directory",
            # dylint は DYLINT_DRIVER_PATH を自分で作らない。
            [sys.executable, "-c", "import pathlib, sys; pathlib.Path(sys.argv[1]).mkdir(parents=True, exist_ok=True)", DRIVER_PATH],
        ),
        Step(
            "Run dylint",
            [
                "cargo", "dylint",
                # ライブラリは sf-lints の固定 tag から取り、--all で全ルールを読み込んで
                # 本体 workspace を解析する。
                "--git", LIBRARY_GIT, "--tag", LIBRARY_TAG,
                "--pattern", LIBRARY_PATTERN, "--all", "--workspace",
            ],
            env={
                # CI は matrix の toolchain を既定にしてから動くが、手元では
                # 既定が stable のことが多い。どちらでも同じ toolchain で動かす。
                "RUSTUP_TOOLCHAIN": TOOLCHAIN,
                "DYLINT_DRIVER_PATH": DRIVER_PATH,
                "DYLINT_RUSTFLAGS": " ".join(f"-D {rule}" for rule in RULES),
            },
        ),
    ),
)
