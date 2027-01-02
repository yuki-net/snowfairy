"""開発者とCIが同じ検証を実行するための入口。

surfaceは repository / rust_core / host / desktop のいずれか。
backend は rust_core + host のエイリアスとして残す。
cargo の対象 crate は `tools/ci/verification.py` のスコープ表を正本にする。
"""

import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from tools.ci.verification import scope_args  # noqa: E402

STAGES = ("architecture", "format", "check", "test", "lint", "build")
SURFACES = ("repository", "rust_core", "host", "desktop", "backend")


def surface_args(surface: str) -> list[str]:
    if surface == "repository":
        return []
    if surface == "rust_core":
        return scope_args("rust_core")
    if surface == "host":
        return scope_args("host")
    if surface == "desktop":
        return scope_args("desktop")
    if surface == "backend":
        return [*scope_args("rust_core"), *scope_args("host")]
    raise SystemExit(f"unknown surface: {surface}")


def commands(surface, stage):
    if stage == "architecture":
        cmds = []
        if surface == "repository":
            cmds.append([sys.executable, "-m", "unittest", "discover", "-s", "tools/ci", "-p", "test_*.py"])
            cmds.append([sys.executable, "-m", "unittest", "tools.extensions.test_package"])
            cmds.append([sys.executable, "-m", "tools.extensions.check"])
        if surface in ("repository", "desktop"):
            cmds.append([sys.executable, "-m", "unittest", "discover", "-s", "tools", "-p", "test_dev_commands.py"])
        if surface in ("repository", "backend", "rust_core", "host"):
            cmds.append([sys.executable, "-m", "unittest", "discover", "-s", "tools", "-p", "test_*.py"])
        cmds.append([sys.executable, "-m", "tools.ci.sf_lints"])
        return cmds if cmds else [[sys.executable, "-c", "pass"]]
    if stage == "format":
        return [["cargo", "fmt", "--all", "--", "--check"]]

    if surface == "repository":
        return [[sys.executable, "-c", "pass"]]

    action = "clippy" if stage == "lint" else stage
    command = ["cargo", action, "--locked", *surface_args(surface), "--all-targets"]
    if stage == "lint":
        command += ["--", "-D", "warnings"]
    return [command]


def run(surface, stage=None):
    for current in (stage,) if stage else STAGES:
        for command in commands(surface, current):
            print("+ " + " ".join(command), flush=True)
            subprocess.run(command, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("surface", choices=SURFACES)
    parser.add_argument("stage", nargs="?", choices=STAGES)
    args = parser.parse_args()
    try:
        run(args.surface, args.stage)
    except subprocess.CalledProcessError as error:
        return error.returncode
    return 0


if __name__ == "__main__":
    sys.exit(main())
