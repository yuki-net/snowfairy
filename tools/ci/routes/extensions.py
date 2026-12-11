"""Extensions route: Windows の拡張実行基盤（native ABI・署名・ロック・PTY）の検証。

個別拡張の検証は持たない。Git 拡張は `git_extensions` route が持つ。
"""

import sys

from tools.ci.model import PYTHON_VERSION, Route, Step


def py(*args):
    return [sys.executable, *args]


# 承認済み拡張の native 実行と PTY。Host の build 結果ではなく拡張側の検証なので
# 独立した route で走らせる。
# 実行順は fixture のビルドを先頭に、検証対象の依存順で並べる。
STEPS = (
    Step(
        "Build native extension fixture",
        ["cargo", "build", "--locked", "--manifest-path", "external-extensions/examples/native-extension/Cargo.toml",
         "--target-dir", "target/native-extension"],
    ),
    Step("Test extension-runtime native", ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--lib", "native::tests"]),
    Step(
        "Test staged image is locked",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--lib",
         "staged_image_is_locked_until_extension_is_unloaded", "--", "--ignored"],
    ),
    Step(
        "Test supervisor keeps invocation context",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--test", "supervisor",
         "native_image_runs_in_worker_and_preserves_invocation_context", "--", "--ignored"],
    ),
    Step(
        "Test native extension host",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--test", "native", "--", "--ignored"],
    ),
    Step("Test local-process pty", ["cargo", "test", "--locked", "-p", "sf-host-local-process", "pty::tests"]),
    Step(
        "Build extension host",
        ["cargo", "build", "--locked", "-p", "sf-host-extension-runtime", "--bin", "lapis-extension-host"],
    ),
    Step(
        "Test signed native package in host",
        ["cargo", "test", "--locked", "-p", "sf-host", "signed_native_package_runs_in_extension_host", "--", "--ignored"],
    ),
    Step(
        "Build pty example extension",
        ["cargo", "build", "--locked", "--manifest-path", "external-extensions/examples/pty-extension/Cargo.toml",
         "--target", "wasm32-wasip2", "--target-dir", "target/pty-extension"],
        # PTY 拡張の wasm と、それを動かす Host 側の PTY 実装だけが入力。
        paths=(
            "external-extensions/examples/pty-extension/",
            "crates/sf-extension-api/wit/pty-v1/",
            "crates/sf-host-local-process/",
            "crates/sf-host-extension-runtime/",
            "Cargo.toml", "Cargo.lock", ".cargo/",
        ),
    ),
    Step(
        "Test approved wasm pty",
        ["cargo", "test", "--locked", "-p", "sf-host", "approved_wasm_uses_host_pty_and_shutdown_reclaims_it", "--", "--ignored"],
        paths=(
            "external-extensions/examples/pty-extension/",
            "crates/sf-extension-api/wit/pty-v1/",
            "crates/sf-host-local-process/",
            "crates/sf-host-extension-runtime/",
            "Cargo.toml", "Cargo.lock", ".cargo/",
        ),
    ),
)

ROUTE = Route(
    key="extensions",
    name="Extensions",
    # 承認済み拡張の native 実行は Windows の Host バイナリと PTY を前提にする。
    runs_on=("windows",),
    # ダミー fixture のビルドと native / PTY 検証だけを持つ。job の後処理で
    # target/ のキャッシュ保存に数分かかるため、上限は保存分を含めて決める。
    timeout_minutes=60,
    python=PYTHON_VERSION,
    rust=True,
    rust_components="rustfmt, clippy",
    rust_targets="wasm32-wasip2",
    # Host と同じキーを復元し、保存はしない（`cache_save_os` は既定の空）。
    cache=True,
    cache_key="-build",
    # Step.paths の判定で base との merge-base まで見るため全履歴を取る。
    checkout_depth=0,
    steps=STEPS,
)
