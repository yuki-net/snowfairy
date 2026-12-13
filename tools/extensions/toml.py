"""`.sfext` の manifest（`extension.toml`）を書くための最小の TOML writer。

読む側は `tomllib` を使う。書く側だけをここに置くのは、`tomllib` に writer が無く、
外部依存を増やしたくないためである。扱うのは manifest に現れる型だけとし、
それ以外は例外にする。
"""

from __future__ import annotations

import json
import re

BARE_KEY = re.compile(r"^[A-Za-z0-9_-]+$")


def dumps(table: dict[str, object]) -> bytes:
    """table を TOML の bytes にする。key は与えた順に書く。"""
    lines: list[str] = []
    _write_table(table, (), lines)
    return ("\n".join(lines) + "\n").encode("utf-8")


def _write_table(table: dict[str, object], path: tuple[str, ...], lines: list[str]) -> None:
    scalars: list[tuple[str, object]] = []
    arrays: list[tuple[str, list[object]]] = []
    tables: list[tuple[str, dict[str, object]]] = []
    table_arrays: list[tuple[str, list[dict[str, object]]]] = []
    for key, value in table.items():
        if isinstance(value, dict):
            tables.append((key, value))
        elif isinstance(value, list) and value and all(isinstance(item, dict) for item in value):
            table_arrays.append((key, value))
        elif isinstance(value, list):
            arrays.append((key, value))
        elif isinstance(value, (str, int, bool)):
            scalars.append((key, value))
        else:
            raise ValueError(f"TOML に書けない値です: {key}")

    for key, value in scalars:
        lines.append(f"{_key(key)} = {_scalar(value)}")
    for key, value in arrays:
        lines.append(f"{_key(key)} = [{', '.join(_scalar(item) for item in value)}]")
    for key, value in tables:
        lines.append("")
        lines.append(f"[{_dotted(path + (key,))}]")
        _write_table(value, path + (key,), lines)
    for key, items in table_arrays:
        for item in items:
            lines.append("")
            lines.append(f"[[{_dotted(path + (key,))}]]")
            _write_table(item, path + (key,), lines)


def _dotted(path: tuple[str, ...]) -> str:
    return ".".join(_key(part) for part in path)


def _key(key: str) -> str:
    return key if BARE_KEY.match(key) else json.dumps(key, ensure_ascii=False)


def _scalar(value: object) -> str:
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    raise ValueError(f"TOML に書けない値です: {value!r}")
