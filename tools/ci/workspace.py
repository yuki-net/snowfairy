"""workspace の crate 名・種別・path 依存グラフを Cargo.toml から読む。

ルールや route がそれぞれ `Cargo.toml` を解釈すると、除外リストと実体がずれる。
ここを唯一の読み取り口にし、検証スコープと path routing はこの結果を使う。
"""

from __future__ import annotations

import tomllib
from dataclasses import dataclass
from pathlib import Path

from tools.ci.model import ROOT

CRATES_DIRECTORY = "crates"


@dataclass(frozen=True)
class Crate:
    name: str
    directory: str
    kind: str | None
    dependencies: tuple[str, ...]


def _path_dependency_name(base: Path, entry: object, known: dict[str, str]) -> str | None:
    if not isinstance(entry, dict):
        return None
    path = entry.get("path")
    if not isinstance(path, str):
        return None
    target = (base / path).resolve()
    package = entry.get("package")
    if isinstance(package, str):
        return package
    return known.get(str(target))


def _dependency_tables(manifest: dict) -> list[dict]:
    tables = []
    for section in ("dependencies", "dev-dependencies", "build-dependencies"):
        table = manifest.get(section)
        if isinstance(table, dict):
            tables.append(table)
    target = manifest.get("target")
    if isinstance(target, dict):
        for settings in target.values():
            if not isinstance(settings, dict):
                continue
            for section in ("dependencies", "dev-dependencies", "build-dependencies"):
                table = settings.get(section)
                if isinstance(table, dict):
                    tables.append(table)
    return tables


def load_workspace(root: Path = ROOT) -> dict[str, Crate]:
    """`crates/<directory>/Cargo.toml` を読み、crate 名 -> Crate を返す。"""
    crate_root = root / CRATES_DIRECTORY
    manifests: dict[Path, dict] = {}
    directories: dict[str, tuple[str, str | None, Path]] = {}
    if crate_root.is_dir():
        for directory in sorted(crate_root.iterdir()):
            manifest_path = directory / "Cargo.toml"
            if not manifest_path.is_file():
                continue
            manifest = tomllib.loads(manifest_path.read_text(encoding="utf-8"))
            package = manifest.get("package")
            if not isinstance(package, dict) or not isinstance(package.get("name"), str):
                continue
            name = package["name"]
            metadata = package.get("metadata")
            snowfairy = metadata.get("snowfairy") if isinstance(metadata, dict) else None
            kind = snowfairy.get("kind") if isinstance(snowfairy, dict) else None
            manifests[manifest_path.resolve()] = manifest
            directories[name] = (directory.name, kind if isinstance(kind, str) else None, manifest_path)

    known = {
        str(manifest_path.resolve().parent): name
        for name, (_, _, manifest_path) in directories.items()
    }
    crates: dict[str, Crate] = {}
    for name, (directory_name, kind, manifest_path) in directories.items():
        manifest = manifests[manifest_path.resolve()]
        dependencies: list[str] = []
        for table in _dependency_tables(manifest):
            for entry in table.values():
                dependency = _path_dependency_name(manifest_path.parent, entry, known)
                if dependency is not None and dependency != name and dependency not in dependencies:
                    dependencies.append(dependency)
        crates[name] = Crate(
            name=name,
            directory=f"{CRATES_DIRECTORY}/{directory_name}",
            kind=kind,
            dependencies=tuple(dependencies),
        )
    return crates


WORKSPACE = load_workspace()


def workspace_packages() -> tuple[str, ...]:
    return tuple(WORKSPACE)


def dependents_of(package: str) -> frozenset[str]:
    """`package` に直接的・間接的に依存する workspace の crate。"""
    if package not in WORKSPACE:
        raise KeyError(package)
    reverse: dict[str, list[str]] = {name: [] for name in WORKSPACE}
    for name, crate in WORKSPACE.items():
        for dependency in crate.dependencies:
            if dependency in reverse:
                reverse[dependency].append(name)
    found: set[str] = set()
    pending = [package]
    while pending:
        current = pending.pop()
        for dependent in reverse.get(current, ()):
            if dependent not in found:
                found.add(dependent)
                pending.append(dependent)
    return frozenset(found)
