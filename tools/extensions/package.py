"""拡張の `.sfext`（zip）を作る。秘密鍵はファイルからだけ読む。

入力は作者が書く `extension.toml` で、配布物に入る `extension.toml` とは別物である。
作者は同梱する file を列挙しない。エントリポイント・`localizations`・`assets` から
集め、SHA-256 と署名を付けた manifest を package の中へ書く。
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import os
import re
import tempfile
import tomllib
import zipfile
from pathlib import Path, PurePosixPath

from tools.extensions import toml as toml_writer
from tools.release import ed25519
from tools.release.manifest import canonical_bytes

MANIFEST_SCHEMA = 3
CONTRACT_PREFIX = "snowfairy."
ENTRY = "extension.wasm"
NATIVE_DIRECTORY = "native"
REQUIREMENT_PATTERN = re.compile(r"^[0-9A-Za-z.*^~<>=+, \-]+$")


def validate_manifest(metadata: object) -> None:
    """作者が書く `extension.toml` の形を検証する。file の実在は package() が確認する。"""
    required = {"id", "version", "name", "requires"}
    allowed = required | {"assets", "capabilities", "bundled", "dispatch", "localizations"}
    if not isinstance(metadata, dict) or not required <= set(metadata) <= allowed:
        raise ValueError("extension.toml の項目が不正です")
    if not isinstance(metadata["id"], str) or not isinstance(metadata["version"], str):
        raise ValueError("拡張 ID と version は文字列が必要です")
    if metadata["id"] == "snowfairy.core":
        raise ValueError("snowfairy.core は本体の翻訳先として予約されています")
    if not isinstance(metadata["name"], str) or not 0 < len(metadata["name"]) <= 128:
        raise ValueError("name は 1〜128 byte の文字列が必要です")
    requires = metadata["requires"]
    if not isinstance(requires, dict) or not requires or len(requires) > 64:
        raise ValueError("requires は 1〜64 件の table が必要です")
    for key, requirement in requires.items():
        if (not isinstance(key, str) or not key or len(key) > 64
                or not isinstance(requirement, str)
                or not REQUIREMENT_PATTERN.match(requirement)):
            raise ValueError(f"requires の契約名または版の条件が不正です: {key}")
    assets = metadata.get("assets", [])
    if (not isinstance(assets, list)
            or any(not isinstance(name, str) or not name for name in assets)):
        raise ValueError("assets は path の配列が必要です")
    localizations = metadata.get("localizations", [])
    if not isinstance(localizations, list) or len(localizations) > 64:
        raise ValueError("localizations は 64 件以下の配列が必要です")
    seen = set()
    for entry in localizations:
        if (not isinstance(entry, dict)
                or not {"locale", "path"} <= set(entry)
                or not set(entry) <= {"locale", "path", "name", "target"}):
            raise ValueError("localizations の項目が不正です")
        for field in ("locale", "path", "target"):
            if field in entry and (not isinstance(entry[field], str) or not entry[field]):
                raise ValueError("localizations の locale / path / target は文字列が必要です")
        if "name" in entry and (not isinstance(entry["name"], str) or not entry["name"]):
            raise ValueError("localizations の name は文字列が必要です")
        key = (entry.get("target", ""), entry["locale"])
        if key in seen:
            raise ValueError(f"localizations の target と言語が重複しています: {entry['locale']}")
        seen.add(key)
    if "bundled" in metadata and metadata["bundled"] is not True:
        raise ValueError("bundled は true だけが有効です（省略時は false）")
    if "dispatch" in metadata:
        validate_dispatch(metadata["dispatch"])
    if "capabilities" in metadata:
        validate_capabilities(metadata["capabilities"])


def validate_capabilities(capabilities: object) -> None:
    if (not isinstance(capabilities, list) or not capabilities or len(capabilities) > 64
            or any(not isinstance(item, dict) or set(item) != {"id", "version"}
                   or not isinstance(item["id"], str) or not isinstance(item["version"], str)
                   for item in capabilities)):
        raise ValueError("capabilities が不正です")
    seen = set()
    for item in capabilities:
        identifier, version = item["id"], item["version"]
        if (len(identifier) > 64 or not re.fullmatch(r"[a-z0-9_.-]+", identifier)
                or identifier.startswith(".") or identifier.endswith(".")
                or not re.fullmatch(r"[1-9][0-9]*\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version)
                or any(int(part) > 2**64 - 1 for part in version.split("."))
                or (identifier, version) in seen):
            raise ValueError("capability の ID または version が不正です")
        seen.add((identifier, version))


def _valid_operation(value: object) -> bool:
    """操作名は拡張が自由に決める。記号と長さだけを制限する（Host の parser と同じ規則）。"""
    return (isinstance(value, str) and 0 < len(value) <= 128
            and all(character.isascii() and (character.isalnum() or character in ".-_")
                    for character in value))


def _valid_capability(value: object) -> bool:
    return isinstance(value, str) and bool(value)


def validate_dispatch(dispatch: object) -> None:
    """dispatch 宣言を検証する。Host はこの宣言だけを読んで能力と resource を決める。

    受理条件は `crates/sf-host-extensions-entry/src/package/manifest.rs` の parser と揃える。
    ここで通して Host が拒否すると、配布物を作れても導入できない。
    """
    allowed = {"operations", "payload_capabilities", "default", "resource_fields", "manage_operations"}
    if not isinstance(dispatch, dict) or not set(dispatch) <= allowed:
        raise ValueError("dispatch が不正です")
    operations = dispatch.get("operations", {})
    if (not isinstance(operations, dict) or len(operations) > 128
            or any(not _valid_operation(key) or not _valid_capability(value)
                   for key, value in operations.items())):
        raise ValueError("dispatch.operations が不正です")
    resources = dispatch.get("resource_fields", {})
    if (not isinstance(resources, dict) or len(resources) > 64
            or any(not _valid_operation(key) or not isinstance(value, str)
                   or not 0 < len(value) <= 64
                   for key, value in resources.items())):
        raise ValueError("dispatch.resource_fields が不正です")
    manage = dispatch.get("manage_operations", [])
    if (not isinstance(manage, list) or len(manage) > 128
            or any(not _valid_operation(name) for name in manage)
            or len(set(manage)) != len(manage)):
        raise ValueError("dispatch.manage_operations が不正です")
    if "default" in dispatch and not _valid_capability(dispatch["default"]):
        raise ValueError("dispatch.default が不正です")
    rules = dispatch.get("payload_capabilities", [])
    if not isinstance(rules, list) or len(rules) > 64:
        raise ValueError("dispatch.payload_capabilities が不正です")
    for rule in rules:
        if (not isinstance(rule, dict)
                or set(rule) != {"operation", "pointer", "values", "capability"}
                or not _valid_operation(rule["operation"])
                or not isinstance(rule["pointer"], str)
                or not rule["pointer"].startswith("/")
                or not 0 < len(rule["pointer"]) <= 128
                or not _valid_capability(rule["capability"])
                or not isinstance(rule["values"], list)
                or not 0 < len(rule["values"]) <= 32
                or any(not isinstance(value, str) for value in rule["values"])):
            raise ValueError("dispatch.payload_capabilities が不正です")


def _package_paths(source: Path, metadata: dict) -> list[str]:
    """manifest が指す file と、source にある実行コードを集める。

    作者に file を列挙させると、同じ path を 2 回書いたり指定を忘れたりしやすい。
    `localizations` とエントリポイントから決め、`assets` は残りの任意アセットだけにする。
    """
    names: list[str] = []
    if (source / ENTRY).is_file():
        names.append(ENTRY)
    for entry in metadata.get("localizations", []):
        names.append(entry["path"])
    names.extend(metadata.get("assets", []))
    native = source / NATIVE_DIRECTORY
    if native.is_dir():
        for entry in sorted(native.iterdir()):
            if entry.is_file():
                names.append(f"{NATIVE_DIRECTORY}/{entry.name}")
    unique: list[str] = []
    for name in names:
        if name not in unique:
            unique.append(name)
    return unique


def package(source: Path, output: Path, *, seed: bytes | None, key_id: str | None) -> None:
    source = source.resolve(strict=True)
    metadata_path = source / "extension.toml"
    if metadata_path.is_symlink() or metadata_path.stat().st_size > 1024 * 1024:
        raise ValueError("extension.toml が不正または大きすぎます")
    metadata = tomllib.loads(metadata_path.read_text(encoding="utf-8"))
    validate_manifest(metadata)
    if (seed is None) != (key_id is None) or (key_id is not None and not key_id):
        raise ValueError("署名には秘密鍵と key ID の両方が必要です")
    if seed is not None and len(seed) != 32:
        raise ValueError("秘密鍵 seed は 32 byte 必要です")
    paths = _package_paths(source, metadata)
    entries = {}
    folded = {"extension.toml"}
    total = 0
    output_path = output.resolve()
    if output_path == metadata_path:
        raise ValueError("出力先に extension.toml を指定できません")
    for name in paths:
        if not isinstance(name, str) or len(name.encode("utf-8")) > 255:
            raise ValueError("file path が不正です")
        path = PurePosixPath(name)
        if (not name or name != path.as_posix() or path.is_absolute() or "\\" in name
                or ":" in name
                or any(part in ("", ".", "..") or part.endswith((".", " "))
                       for part in name.split("/"))
                or name.lower() in folded):
            raise ValueError(f"file path が不正または重複しています: {name}")
        folded.add(name.lower())
        current = source
        for part in path.parts:
            current = current / part
            if current.is_symlink():
                raise ValueError(f"symlink は含められません: {name}")
        if current == output_path:
            raise ValueError(f"出力先に入力 file を指定できません: {name}")
        if not current.is_file() or current.stat().st_size > 32 * 1024 * 1024:
            raise ValueError(f"file が存在しないか大きすぎます: {name}")
        with current.open("rb") as handle:
            data = handle.read(32 * 1024 * 1024 + 1)
        if len(data) > 32 * 1024 * 1024:
            raise ValueError(f"file が大きすぎます: {name}")
        total += len(data)
        if total > 64 * 1024 * 1024:
            raise ValueError("package が大きすぎます")
        entries[name] = data
    manifest: dict[str, object] = {
        "schema": MANIFEST_SCHEMA,
        "kind": "extension",
        "id": metadata["id"],
        "version": metadata["version"],
        "name": metadata["name"],
        "requires": {
            key.removeprefix(CONTRACT_PREFIX): requirement
            for key, requirement in metadata["requires"].items()
        },
        "files": [{"path": name, "sha256": hashlib.sha256(data).hexdigest()}
                  for name, data in sorted(entries.items())],
    }
    # 署名対象に含めるため、署名の前に manifest へ写す。Host はこの宣言だけを読む。
    if "capabilities" in metadata:
        manifest["capabilities"] = metadata["capabilities"]
    if "dispatch" in metadata:
        manifest["dispatch"] = metadata["dispatch"]
    if metadata.get("bundled") is True:
        manifest["bundled"] = True
    if metadata.get("localizations"):
        manifest["localizations"] = metadata["localizations"]
    if seed is not None:
        manifest["key_id"] = key_id
        manifest["signature"] = base64.b64encode(
            ed25519.sign(seed, canonical_bytes(manifest))).decode("ascii")
    manifest_bytes = toml_writer.dumps(manifest)
    if len(manifest_bytes) > 32 * 1024 * 1024 or total + len(manifest_bytes) > 64 * 1024 * 1024:
        raise ValueError("manifest を含む package が大きすぎます")
    output.parent.mkdir(parents=True, exist_ok=True)
    fd, temp_name = tempfile.mkstemp(prefix=".sfext-", dir=output.parent)
    try:
        with os.fdopen(fd, "w+b") as file:
            with zipfile.ZipFile(file, "w", compression=zipfile.ZIP_DEFLATED) as archive:
                def write(member: str, data: bytes) -> None:
                    info = zipfile.ZipInfo(member, date_time=(1980, 1, 1, 0, 0, 0))
                    info.create_system = 3
                    info.external_attr = 0o100644 << 16
                    info.compress_type = zipfile.ZIP_DEFLATED
                    archive.writestr(info, data)

                write("extension.toml", manifest_bytes)
                for member, data in sorted(entries.items()):
                    write(member, data)
        if os.path.getsize(temp_name) > 64 * 1024 * 1024:
            raise ValueError("圧縮後の package が大きすぎます")
        os.replace(temp_name, output)
    finally:
        if os.path.exists(temp_name):
            os.unlink(temp_name)


def main() -> None:
    parser = argparse.ArgumentParser(description="拡張 package を作成する")
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    auth = parser.add_mutually_exclusive_group(required=True)
    auth.add_argument("--development", action="store_true")
    auth.add_argument("--seed-file", type=Path)
    parser.add_argument("--key-id")
    args = parser.parse_args()
    if args.development and args.key_id:
        parser.error("--development に --key-id は指定できません")
    if args.seed_file and not args.key_id:
        parser.error("--seed-file には --key-id が必要です")
    package(args.source, args.output, seed=args.seed_file.read_bytes() if args.seed_file else None, key_id=args.key_id)


if __name__ == "__main__":
    main()
