"""文書が指す repository 内の path が実在するかを検査する。

移設や削除で古くなった path を文書に残さないための検査。backtick で囲んだ path と
相対リンクを、文書のある場所と repository の根の両方から解決する。gitignore された
生成物の path は実在しなくてよい。別の repository の path は `yuki-net/<repo>/...` と
書けば、先頭が repository 内に無いため対象外になる。
"""

from __future__ import annotations

import fnmatch
import re
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# 第三者のコードの文書は対象外にする。
SKIPPED_PREFIXES = ("vendor/",)
CODE = re.compile(r"`([^`\s]+)`")
LINK = re.compile(r"\]\(([^)\s#]+)(?:#[^)]*)?\)")
# glob・placeholder を含むものは具体的な path ではない。
PATTERN = re.compile(r"[*<>{}]")


def tracked_files(root: Path) -> list[str]:
    output = subprocess.run(["git", "ls-files"], cwd=root, check=True, capture_output=True, text=True)
    return output.stdout.splitlines()


def tracked_markdown(root: Path) -> list[str]:
    return [
        path for path in tracked_files(root)
        if path.endswith(".md") and not path.startswith(SKIPPED_PREFIXES)
    ]


def ignore_patterns(root: Path) -> list[str]:
    lines = (root / ".gitignore").read_text(encoding="utf-8").splitlines()
    return [line.strip() for line in lines if line.strip() and not line.startswith("#")]


def ignored(patterns: list[str], path: str) -> bool:
    """ルートの .gitignore の規則で無視される path か。git の実装差（OS ごとの挙動）に依存しない。"""
    parts = path.strip("/").split("/")
    for pattern in patterns:
        name = pattern.strip("/")
        if pattern.startswith("/") or "/" in name:
            anchored = name.split("/")
            if parts[: len(anchored)] == anchored:
                return True
        elif any(fnmatch.fnmatchcase(part, name) for part in parts):
            return True
    return False


def missing_paths(root: Path, document: str, text: str) -> list[str]:
    base = (root / document).parent
    top_level = {path.split("/")[0] for path in tracked_files(root)}
    patterns = ignore_patterns(root)
    missing = []
    for number, line in enumerate(text.splitlines(), start=1):
        for match in CODE.finditer(line):
            path = re.sub(r":\d+(?::\d+)?$", "", match.group(1))
            if "/" not in path or PATTERN.search(path) or path.split("/")[0] not in top_level:
                continue
            if not ((root / path).exists() or (base / path).exists() or ignored(patterns, path)):
                missing.append(f"{document}:{number}: `{path}`")
        for match in LINK.finditer(line):
            target = match.group(1)
            if "://" in target or target.startswith("mailto:"):
                continue
            if not (base / target).exists():
                missing.append(f"{document}:{number}: ({target})")
    return missing


class DocumentPathTests(unittest.TestCase):
    def test_documents_point_to_existing_paths(self):
        missing = []
        for document in tracked_markdown(ROOT):
            missing += missing_paths(ROOT, document, (ROOT / document).read_text(encoding="utf-8"))
        self.assertEqual(missing, [], "文書の path を現在の配置へ直してください:\n" + "\n".join(missing))

    def test_stale_paths_are_reported(self):
        text = "\n".join((
            "`crates/sf-app-core/src/client_state/mod.rs`",
            "[古い](missing.md)",
            "`crates/sf-*` `tools/ci/routes/<route>.py` `yuki-net/sf-lints/crates/sf-lint-spec`",
            "`tools/ci/paths.py:10` `web/dist`",
        ))
        self.assertEqual(missing_paths(ROOT, "docs/README.md", text), [
            "docs/README.md:1: `crates/sf-app-core/src/client_state/mod.rs`",
            "docs/README.md:2: (missing.md)",
        ])


if __name__ == "__main__":
    unittest.main()
