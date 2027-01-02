"""lint の単一入口。fast は静的検査、full は clippy と dylint も含めて全診断を集める。

- `python -m tools.ci.lint --fast` : コミット時向け。sf-lint-cli と CI 不変条件の確認だけ
- `python -m tools.ci.lint`        : full。fast + clippy + dylint を順に実行し、
  途中で失敗しても残りのエンジンを実行して全結果を出す
"""

from __future__ import annotations

import argparse
import subprocess
import sys

from tools.ci import report, run
from tools.ci.console import configure
from tools.ci.model import ROOT
from tools.ci.routes import route_for

STATIC_COMMANDS: tuple[tuple[str, list[str]], ...] = (
    ("sf-lint-cli", [sys.executable, "-m", "tools.ci.sf_lints"]),
    (
        "ci-invariants",
        [sys.executable, "-m", "unittest", "discover", "-s", "tools/ci", "-p", "test_*.py"],
    ),
)


def run_static() -> bool:
    """sf-lint-cli と CI 定義の不変条件テストを両方実行し、結果を集める。"""
    ok = True
    for name, command in STATIC_COMMANDS:
        print(f"+ [{name}] {' '.join(command)}", flush=True)
        completed = subprocess.run(command, cwd=ROOT)
        ok = ok and completed.returncode == 0
    return ok


def run_clippy(quiet: bool = False) -> bool:
    route = route_for("lint")
    payload = run.execute(
        route,
        ["Lint backend", "Lint all crates"],
        quiet=quiet,
    )
    return bool(payload["ok"])


def run_dylint(quiet: bool = False) -> bool:
    route = route_for("dylint")
    missing = run.missing_prerequisites(route)
    if missing:
        report.error(
            f"dylint needs {', '.join(missing)} on this machine; full lint には cargo-dylint / dylint-link が必要"
        )
        return False
    payload = run.execute(route, None, quiet=quiet)
    return bool(payload["ok"])


def main() -> int:
    configure()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fast", action="store_true", help="静的検査だけを実行する")
    parser.add_argument("--quiet", action="store_true", help="失敗 step の抜粋を出さない")
    args = parser.parse_args()

    results: list[tuple[str, bool]] = []
    results.append(("static", run_static()))
    if not args.fast:
        results.append(("clippy", run_clippy(args.quiet)))
        results.append(("dylint", run_dylint(args.quiet)))

    print()
    for name, ok in results:
        print(f"lint: {name}: {'pass' if ok else 'fail'}")
    return 0 if all(ok for _, ok in results) else 1


if __name__ == "__main__":
    sys.exit(main())
