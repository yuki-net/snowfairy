"""sf-lints の `sf-lint-cli` を固定した版で取得し、本体を検査する。

ルールの実装・テスト・理由カタログは別リポジトリ `yuki-net/sf-lints` が持つ。本体は release の
バイナリを版と SHA-256 で固定して取得する。dylint route も同じ版を参照する。版を上げるときは
`VERSION` と `ASSETS` を同じ PR で更新する。
"""

import hashlib
import os
import platform
import re
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path

from tools.ci.console import configure
from tools.ci.model import ROOT

REPOSITORY = "https://github.com/yuki-net/sf-lints"
VERSION = "v0.0.1"

# (OS, machine) -> (release の asset 名, SHA-256)
ASSETS = {
    ("Linux", "x86_64"): (
        "sf-lint-cli-x86_64-unknown-linux-gnu",
        "35e2c8c7f365193ba866a54ade807282101a315d93ae76701096997122088cdb",
    ),
    ("Windows", "amd64"): (
        "sf-lint-cli-x86_64-pc-windows-msvc.exe",
        "61a0a2bdd191bf53db5b6f48ed10f4d4dfe70ea07fc7d677c95b4adbca81e2f7",
    ),
}

# `target/` は版管理の対象外で、sf-lint-cli の走査からも外れる。
CACHE = ROOT / "target" / "sf-lints" / VERSION

# `path:line:column: error[rule]: message`。診断の本体行だけを拾う。
DIAGNOSTIC = re.compile(r"^(.+?):(\d+):(\d+): error\[([^\]]+)\]: (.*)$")

# #691 の移行が終わるまでの許可。ルール名だけでなく依存元 -> 依存先まで固定する。
# 同じ manifest に別の禁止依存が増えても、その診断は残る。
# 例: `sf-host -> sf-app-core: host から sf_app_core への禁止依存`
ALLOWED = {
    "crates/sf-host/Cargo.toml": (("arch::boundary_layer_dependency", "sf-host -> sf-app-core"),),
}


def is_allowed(path, rule, message):
    return any(
        rule == allowed_rule and message.startswith(f"{edge}:")
        for allowed_rule, edge in ALLOWED.get(path, ())
    )


def filter_allowed(text):
    """許可した診断を落とし、(残りの行, 落とした件数) を返す。"""
    kept = []
    allowed = 0
    in_diagnostic = False
    dropped = False
    for line in text.splitlines(keepends=True):
        diagnostic = DIAGNOSTIC.match(line)
        if diagnostic:
            path, rule, message = diagnostic.group(1), diagnostic.group(4), diagnostic.group(5)
            dropped = is_allowed(path, rule, message)
            in_diagnostic = True
            if dropped:
                allowed += 1
            else:
                kept.append(line)
            continue
        # 診断の続き行（`  = help:` / `  = doc:`）。
        if in_diagnostic and line.startswith("  "):
            if not dropped:
                kept.append(line)
            continue
        in_diagnostic = False
        dropped = False
        # 件数のサマリは落とし、呼び出し側で出し直す。
        if line.startswith("sf-lint-cli: ") and line.rstrip().endswith("件の違反"):
            continue
        kept.append(line)
    return kept, allowed


def matches(path: Path, digest: str) -> bool:
    return path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == digest


def download(asset: str, digest: str, destination: Path) -> None:
    url = f"{REPOSITORY}/releases/download/{VERSION}/{asset}"
    print(f"download {url}", flush=True)
    with urllib.request.urlopen(url, timeout=120) as response:
        content = response.read()
    actual = hashlib.sha256(content).hexdigest()
    if actual != digest:
        raise RuntimeError(f"{asset} の SHA-256 が一致しない（期待 {digest}、実際 {actual}）")
    destination.parent.mkdir(parents=True, exist_ok=True)
    # route は並列に走るため、書き切ったファイルを置き換える。
    handle, temporary = tempfile.mkstemp(dir=destination.parent)
    try:
        with os.fdopen(handle, "wb") as output:
            output.write(content)
        os.chmod(temporary, 0o755)
        try:
            os.replace(temporary, destination)
        except PermissionError:
            # Windows は実行中のファイルを置き換えられない。並列の取得が先に置いたなら使う。
            if not matches(destination, digest):
                raise
    finally:
        Path(temporary).unlink(missing_ok=True)


def install_from_source() -> Path:
    """release にバイナリが無い環境では、同じ tag からビルドする。"""
    subprocess.run(
        ["cargo", "install", "--locked", "--git", REPOSITORY, "--tag", VERSION,
         "--root", str(CACHE), "sf-lint-cli"],
        check=True,
    )
    suffix = ".exe" if platform.system() == "Windows" else ""
    return CACHE / "bin" / f"sf-lint-cli{suffix}"


def binary() -> Path:
    asset = ASSETS.get((platform.system(), platform.machine().lower()))
    if asset is None:
        return install_from_source()
    name, digest = asset
    destination = CACHE / name
    if not matches(destination, digest):
        download(name, digest, destination)
    return destination


def main() -> int:
    configure()
    cli = str(binary())
    # sf-lint-cli は UTF-8 で書く。Windows の既定 codec で読むと日本語の診断で落ちる。
    result = subprocess.run([cli, "--root", str(ROOT)], capture_output=True)
    output = (result.stdout + result.stderr).decode("utf-8", errors="replace")
    # 0 は違反なし、1 は違反あり、2 以上は CLI 自体の失敗。許可で落とせるのは 1 のときだけ。
    if result.returncode != 1:
        sys.stdout.write(output)
        return result.returncode
    kept, allowed = filter_allowed(output)
    for line in kept:
        sys.stdout.write(line)
    remaining = sum(1 for line in kept if DIAGNOSTIC.match(line))
    if allowed:
        print(f"sf-lint-cli: {remaining} 件の違反（許可 {allowed} 件: #691）", flush=True)
    return 0 if not remaining else 1


if __name__ == "__main__":
    sys.exit(main())
