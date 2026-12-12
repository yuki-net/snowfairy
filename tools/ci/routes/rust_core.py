"""Rust Core route: backend 全体の architecture / format / test / lint と外部拡張。"""

import sys

from tools.ci.model import PYTHON_VERSION, Route, Step
from tools.extensions.check import BUNDLED_SOURCES

RUSTFMT = "rustfmt"
CLIPPY = "clippy"


def py(*args):
    return [sys.executable, *args]


# Rust Core の外部拡張 component 検証。
EXTENSION_STEPS = (
    Step(
        "Build native extension fixture",
        ["cargo", "build", "--locked", "--manifest-path", "external-extensions/examples/native-extension/Cargo.toml",
         "--target-dir", "target/native-extension"],
    ),
    Step("Test extension-runtime native", ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--lib", "native::tests"]),
    Step(
        "Test native extension host",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "--test", "native", "--", "--ignored"],
    ),
    Step(
        "Build external extension example",
        ["cargo", "build", "--locked", "--manifest-path", "external-extensions/examples/external-extension/Cargo.toml",
         "--target", "wasm32-wasip2", "--target-dir", "target/external-extension"],
    ),
    Step(
        "Build extension host",
        ["cargo", "build", "--locked", "-p", "sf-host-extension-runtime", "--bin", "lapis-extension-host"],
    ),
    Step("Smoke extension host", py("-m", "tools.extensions.smoke")),
    Step("Smoke pty extension", py("-m", "tools.extensions.smoke_pty")),
    Step(
        "Stage bundled extensions",
        # 宣言の source 根は external-extensions/（切り離し可能な拡張）と crates/sf-host/bundled/（バンドル拡張、#462）。
        py("-m", "tools.extensions.stage", *BUNDLED_SOURCES, "{runner_temp}/lapis-bundled-input",
           "--debug"),
    ),
    Step(
        "Test independent component packaging",
        ["cargo", "test", "--locked", "-p", "sf-host-extensions-entry", "--test", "package",
         "independent_component_is_packaged_installed_and_activated", "--", "--ignored"],
    ),
)

# Host 配下のうち、Host 専用の末端ではない領域。Host route より先に
# 評価されるので、ここに載せた path は rust_core が主になる。
HOST_SHARED_PATHS = (
    "crates/sf-host-extension-runtime/",
    "crates/sf-host-extensions-entry/",
    "crates/sf-host-local-process/",
    "crates/sf-host-local-terminal/",
    "crates/sf-host-platform/",
    "crates/sf-host-runtime/",
)

ROUTE = Route(
    key="rust_core",
    name="Rust Core",
    runs_on=("linux", "windows"),
    timeout_minutes=40,
    python=PYTHON_VERSION,
    rust=True,
    rust_components=f"{RUSTFMT}, {CLIPPY}",
    rust_targets="wasm32-wasip2",
    cache=True,
    # Linux の build 成果物はこの route が保存する（Linux で Rust をビルドする
    # のは rust_core と lint だけ。lint は clippy 専用なので保存しない）。
    # Windows は Host が保存する。
    cache_key="-build",
    cache_save_os=("linux",),
    steps=(
        Step("Check architecture", py("tools/check.py", "rust_core", "architecture")),
        Step("Test Rust Core", py("tools/check.py", "rust_core", "test")),
        *EXTENSION_STEPS,
    ),
)
