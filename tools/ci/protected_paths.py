"""保護パスの変更検出。

保護パスは PR 全体の性質なので route にせず、`tools/ci/policy.py` が notice と
job summary で通知する。このチェックは失敗せず、現在はレビュー承認もマージ条件に
しない。マージには CI の `Gate` が必須で、強制マージ用の bypass は GitHub
rulesets で管理する。

保護範囲を変えるときは `.github/CODEOWNERS` と同期する。レビュー必須に戻すときも
rulesets を同時に更新する。
"""

import fnmatch

# Policy が通知する path。fnmatch なので `*` は子ディレクトリにも一致する。
PROTECTED = (
    "AGENTS.md",
    "*/AGENTS.md",
    "Cargo.toml",
    ".github/workflows/*",
    ".github/CODEOWNERS",
    "tools/check*.py",
    "tools/ci/*",
    "tools/release/*",
)

GUIDE = "保護パスの変更を通知。マージには CI の Gate が必須"


def pattern_for(path):
    """path が保護パスなら、一致した規則を返す。"""
    for pattern in PROTECTED:
        if fnmatch.fnmatchcase(path, pattern):
            return pattern
    return None


def protected_hits(paths):
    """保護パスに触れた (path, 規則) を返す。"""
    hits = []
    for path in paths:
        pattern = pattern_for(path)
        if pattern is not None:
            hits.append((path, pattern))
    return hits
