"""アーキテクチャ検査の入口。

検査の実装と単体テストは `tools/checks/` に 1 検査 1 ファイルで置く。ここは呼び出しと
エラー集約だけを持ち、検査ロジックを足さない。例外ファイルは持たない。
"""

import json
import subprocess
import sys

from tools.checks.common import ROOT
from tools.checks.dependency import check
from tools.checks.desktop_layout import check_desktop_layout
from tools.checks.direct_path_modules import check_direct_path_modules
from tools.checks.duplicate_type_names import check_duplicate_type_names
from tools.checks.prohibited_comments import check_prohibited_comments


def main():
    metadata = json.loads(
        subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--locked",
                "--no-deps",
                "--format-version",
                "1",
            ],
            cwd=ROOT,
        )
    )
    errors = (
        check(metadata, {})
        + check_desktop_layout()
        + check_duplicate_type_names()
        + check_direct_path_modules()
        + check_prohibited_comments()
    )
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"Architecture OK ({len(metadata['workspace_members'])} crates)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
