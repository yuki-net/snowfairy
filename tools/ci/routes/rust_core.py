"""Rust Core route: backend workspace の architecture と test。"""

import sys

from tools.ci.model import PYTHON_VERSION, Route, Step

RUSTFMT = "rustfmt"
CLIPPY = "clippy"


def py(*args):
    return [sys.executable, *args]


ROUTE = Route(
    key="rust_core",
    name="Rust Core",
    runs_on=("linux", "windows"),
    timeout_minutes=60,
    python=PYTHON_VERSION,
    rust=True,
    rust_components=f"{RUSTFMT}, {CLIPPY}",
    rust_targets="wasm32-wasip2",
    steps=(
        Step("Check architecture", py("tools/check.py", "rust_core", "architecture")),
        Step("Test Rust Core", py("tools/check.py", "rust_core", "test")),
    ),
)
