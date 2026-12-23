"""sf-lints の `sf-lint-cli` を固定した版で取得し、本体を検査する。

ルールの実装・テスト・理由カタログは別リポジトリ `yuki-net/sf-lints` が持つ。本体は `LINT_TAG` の
release からバイナリを取得し、同じ release の `SHA256SUMS` で検証する。版を固定するのは、
sf-lints の規則が変わった release を、本体のソースを直す PR と同時に取り込むため
（版を上げるときは、その版が出す違反を同じ PR で直す）。dylint route も同じ `LINT_TAG` を使う。
"""

import hashlib
import os
import platform
import subprocess
import sys
import tempfile
import urllib.request
from pathlib import Path
from typing import NamedTuple

from tools.ci.console import configure
from tools.ci.model import ROOT

REPOSITORY = "https://github.com/yuki-net/sf-lints"
SHA256SUMS = "SHA256SUMS"

# sf-lint-cli と sf-dylint の両方がこの tag を使う。上げるときは違反を同じ PR で直す。
LINT_TAG = "v0.0.11"

# (OS, machine) -> release の asset 名。digest は release の `SHA256SUMS` から引く。
ASSETS = {
    ("Linux", "x86_64"): "sf-lint-cli-x86_64-unknown-linux-gnu",
    ("Windows", "amd64"): "sf-lint-cli-x86_64-pc-windows-msvc.exe",
}

# `target/` は版管理の対象外で、sf-lint-cli の走査からも外れる。
CACHE = ROOT / "target" / "sf-lints"
# 最後に取得した release の tag と `SHA256SUMS`。取得できない環境でも同じ版を使えるようにする。
CACHED_RELEASE = CACHE / "release"


class Release(NamedTuple):
    """解決した release の tag と、asset 名 -> SHA-256。"""

    tag: str
    digests: dict[str, str]


def matches(path: Path, digest: str) -> bool:
    return path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == digest


def parse_sums(body: str) -> dict[str, str]:
    """`sha256sum` の形式（`<digest>  <名前>`）を asset 名 -> digest にする。"""
    digests = {}
    for line in body.splitlines():
        parts = line.split()
        if len(parts) == 2:
            digests[parts[1].removeprefix("*")] = parts[0]
    return digests


def read_cached_release() -> Release | None:
    """`LINT_TAG` と同じ版で取得済みの内容だけを返す（版が変わったら使わない）。"""
    if not CACHED_RELEASE.is_file():
        return None
    lines = CACHED_RELEASE.read_text(encoding="utf-8").splitlines()
    if not lines or lines[0] != LINT_TAG:
        return None
    return Release(lines[0], parse_sums("\n".join(lines[1:])))


def write_cached_release(release: Release) -> None:
    body = "".join(f"{digest}  {name}\n" for name, digest in sorted(release.digests.items()))
    CACHED_RELEASE.parent.mkdir(parents=True, exist_ok=True)
    CACHED_RELEASE.write_text(f"{release.tag}\n{body}", encoding="utf-8")


def fetch_release() -> Release:
    """固定した版の `SHA256SUMS` を読む。

    取得できないときは、同じ版で取得済みの内容で続ける（オフラインでも同じ版を使える）。
    """
    try:
        url = f"{REPOSITORY}/releases/download/{LINT_TAG}/{SHA256SUMS}"
        with urllib.request.urlopen(url, timeout=30) as response:
            body = response.read().decode("utf-8")
    except OSError as error:
        cached = read_cached_release()
        if cached is None:
            raise
        print(
            f"sf-lint-cli: {LINT_TAG} の SHA256SUMS を取得できないので、前回取得した内容を使う（{error}）",
            flush=True,
        )
        return cached
    release = Release(LINT_TAG, parse_sums(body))
    write_cached_release(release)
    return release


def download(tag: str, asset: str, digest: str, destination: Path) -> None:
    url = f"{REPOSITORY}/releases/download/{tag}/{asset}"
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


def install_from_source(tag: str) -> Path:
    """release にバイナリが無い環境では、同じ tag のソースからビルドする。"""
    subprocess.run(
        ["cargo", "install", "--locked", "--force", "--git", REPOSITORY, "--tag", tag,
         "--root", str(CACHE), "sf-lint-cli"],
        check=True,
    )
    suffix = ".exe" if platform.system() == "Windows" else ""
    return CACHE / "bin" / f"sf-lint-cli{suffix}"


def binary() -> Path:
    release = fetch_release()
    asset = ASSETS.get((platform.system(), platform.machine().lower()))
    if asset is None or asset not in release.digests:
        return install_from_source(release.tag)
    digest = release.digests[asset]
    destination = CACHE / asset
    if not matches(destination, digest):
        download(release.tag, asset, digest, destination)
    return destination


def main() -> int:
    configure()
    cli = str(binary())
    # sf-lint-cli は UTF-8 で書く。Windows の既定 codec で読むと日本語の診断で落ちる。
    result = subprocess.run([cli, "--root", str(ROOT)], capture_output=True)
    sys.stdout.write((result.stdout + result.stderr).decode("utf-8", errors="replace"))
    return result.returncode


if __name__ == "__main__":
    sys.exit(main())
