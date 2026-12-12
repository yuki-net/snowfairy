"""Git Extensions route: Git 拡張の crate と実 Host プロセスでの e2e。

拡張実行基盤（`extensions` route）はダミー fixture で ABI・署名・ロック・PTY の
基盤だけを見る。Git 拡張はその基盤の利用側で、検証の入力が Git 固有の crate と
実 git に限られるため、route を分けて個別拡張の変更だけで回せるようにする。

app-desktop（GPUI）とそれを組み立てる crate はここでビルドしない。この route の
時間を本体アプリのフルビルドに引きずらせないための前提で、
`tools/ci/test_routes_git_extensions.py` が step のコマンド列で固定する。
"""

from tools.ci.model import PYTHON_VERSION, Route, Step

# e2e が読む fixture の相対 path（リポジトリルート基準）。`{root}` は run.py が
# 絶対 path に展開する（テストバイナリの作業ディレクトリは crate ディレクトリのため）。
FIXTURE = {
    "LAPIS_GIT_EXTENSION_DLL": "{root}/target/git-extension/debug/git_extension_native.dll",
    "LAPIS_DEV_EXTENSION_HOST": "{root}/target/debug/lapis-extension-host.exe",
    # fixture の欠落を skip ではなく失敗にする。route の緑 = 実 git の実行。
    "LAPIS_REQUIRE_GIT_FIXTURE": "1",
}

STEPS = (
    Step(
        "Build git extension native image",
        ["cargo", "build", "--locked", "-p", "ext-git-native", "--target-dir", "target/git-extension"],
        timeout_minutes=15,
        # e2e はこの image を fixture として読む。消費側 step の paths は独立に
        # 評価されるため、常に実行しないと e2e だけが選ばれたときに欠ける。
    ),
    # 契約・adapter・Client 状態・native の単体テストを 1 回の cargo で回す。
    # ext-git-ui は GPUI を要求するため Desktop route が持つ
    # （tools/check.py desktop test）。
    Step(
        "Test git extension crates",
        ["cargo", "test", "--locked",
         "-p", "ext-git-contract", "-p", "ext-git-adapter", "-p", "ext-git-state", "-p", "ext-git-native"],
        timeout_minutes=20,
    ),
    Step(
        "Build extension host",
        ["cargo", "build", "--locked", "-p", "sf-host-extension-runtime", "--bin", "lapis-extension-host"],
        timeout_minutes=12,
    ),
    Step(
        "Test git extension e2e (host)",
        ["cargo", "test", "--locked", "-p", "sf-host", "--test", "git_extension_e2e"],
        timeout_minutes=25,
        env=FIXTURE,
        # Client 実装（git-ui / git-state）は Host の e2e の入力ではない。
        paths=(
            "crates/sf-host/tests/git_extension_e2e.rs",
            "crates/sf-host/tests/git_extension_e2e/",
            "crates/sf-host/src/",
            "external-extensions/git-adapter/",
            "external-extensions/git-contract/",
            "external-extensions/git-native/",
            "crates/sf-host-extension-runtime/",
            "crates/sf-extension-api/",
            "Cargo.toml", "Cargo.lock", ".cargo/",
        ),
    ),
)

ROUTE = Route(
    key="git_extensions",
    name="Git Extensions",
    # native 拡張の image は windows-x86_64 のみ（crates/sf-host-extension-runtime の native
    # 読み込みと package の `native/windows-x86_64.dll`）。e2e の fixture も
    # `cfg!(all(windows, target_arch = "x86_64"))` で判定するため Windows で回す。
    runs_on=("windows",),
    # cold の sf-host test バイナリのビルドと e2e を収める上限。warm では数分で
    # 終わる（手元の実測で e2e を含めて 25 秒）。job の後処理のキャッシュ保存分も
    # 含める。
    timeout_minutes=40,
    python=PYTHON_VERSION,
    rust=True,
    rust_components="rustfmt, clippy",
    # Step.paths の判定で base との merge-base まで見るため全履歴を取る。
    checkout_depth=0,
    # Host と同じキーを復元し、保存はしない（`cache_save_os` は既定の空）。
    cache=True,
    cache_key="-build",
    steps=STEPS,
)
