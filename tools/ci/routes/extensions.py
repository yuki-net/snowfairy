"""Extensions route: Windows の拡張実行基盤（native ABI・署名・ロック・PTY）の検証。

個別拡張の検証は持たない。fixture・smoke・packaging もここで一括して検証する。
"""

import sys

from tools.ci.model import PYTHON_VERSION, Route, Step
from tools.extensions.check import BUNDLED_SOURCES


def py(*args):
    return [sys.executable, *args]


PTY_PATHS = (
    "tests/fixtures/pty-extension/",
    "crates/sf-extension-api/wit/pty-v1/",
    "crates/sf-host-platform/src/adapter/process/",
    "crates/sf-host-extensions/",
    "crates/sf-host-extension-runtime/",
    "crates/sf-extension-worker/",
    "Cargo.toml", "Cargo.lock", ".cargo/",
)

STEPS = (
    Step(
        "Build native extension fixture",
        ["cargo", "build", "--locked", "--manifest-path", "tests/fixtures/native-extension/Cargo.toml",
         "--target-dir", "target/native-extension"],
    ),
    Step("Test extension-runtime native", ["cargo", "test", "--locked", "-p", "sf-extension-worker", "--lib", "native::tests"]),
    Step(
        "Test staged image is locked",
        ["cargo", "test", "--locked", "-p", "sf-extension-worker", "--lib",
         "staged_image_is_locked_until_extension_is_unloaded", "--", "--ignored"],
    ),
    Step(
        "Test supervisor keeps invocation context",
        ["cargo", "test", "--locked", "-p", "sf-extension-worker", "--test", "supervisor",
         "native_image_runs_in_worker_and_preserves_invocation_context", "--", "--ignored"],
    ),
    Step(
        "Test native extension host",
        ["cargo", "test", "--locked", "-p", "sf-extension-worker", "--test", "native", "--", "--ignored"],
    ),
    Step("Test host-platform process pty", ["cargo", "test", "--locked", "-p", "sf-host-platform", "process::pty::tests"]),
    Step(
        "Build extension host",
        ["cargo", "build", "--locked", "-p", "sf-extension-worker", "--bin", "lapis-extension-host"],
    ),
    Step(
        "Test signed native package in host",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "signed_native_package_runs_in_extension_host", "--", "--ignored"],
    ),
    Step(
        "Build external extension example",
        ["cargo", "build", "--locked", "--manifest-path", "tests/fixtures/external-extension/Cargo.toml",
         "--target", "wasm32-wasip2", "--target-dir", "target/external-extension"],
    ),
    Step("Smoke extension host", py("-m", "tools.extensions.smoke")),
    Step("Smoke pty extension", py("-m", "tools.extensions.smoke_pty")),
    Step(
        "Build pty example extension",
        ["cargo", "build", "--locked", "--manifest-path", "tests/fixtures/pty-extension/Cargo.toml",
         "--target", "wasm32-wasip2", "--target-dir", "target/pty-extension"],
        paths=PTY_PATHS,
    ),
    Step(
        "Test approved wasm pty",
        ["cargo", "test", "--locked", "-p", "sf-host-extension-runtime", "approved_wasm_uses_host_pty_and_shutdown_reclaims_it", "--", "--ignored"],
        paths=PTY_PATHS,
    ),
    Step(
        "Stage bundled extensions",
        py("-m", "tools.extensions.stage", *BUNDLED_SOURCES, "{runner_temp}/lapis-bundled-input",
           "--debug"),
    ),
    Step(
        "Test independent component packaging",
        ["cargo", "test", "--locked", "-p", "sf-host-extensions", "--test", "package",
         "independent_component_is_packaged_installed_and_activated", "--", "--ignored"],
    ),
)

ROUTE = Route(
    key="extensions",
    name="Extensions",
    runs_on=("windows",),
    timeout_minutes=60,
    python=PYTHON_VERSION,
    rust=True,
    rust_components="rustfmt, clippy",
    rust_targets="wasm32-wasip2",
    steps=STEPS,
)
