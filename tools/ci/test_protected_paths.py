"""保護パス判定（tools/ci/protected_paths.py）のテスト。

保護パスを変更する PR は CODEOWNERS（`@yuki-net/reviews`）の承認が必要になる。判定を
弱める変更（規則の削除・検査ディレクトリの除外）は、このテストが落ちる。
"""

import unittest

from tools.ci.protected_paths import pattern_for, protected_hits


class ProtectedPathTests(unittest.TestCase):
    def test_ci_infrastructure_is_protected(self):
        paths = [
            "tools/ci/plan.py",
            "tools/ci/sf_lints.py",
            "tools/ci/protected_paths.py",
            "tools/check.py",
            ".github/workflows/ci.yml",
            "AGENTS.md",
        ]
        self.assertEqual(len(protected_hits(paths)), len(paths))

    def test_workspace_lint_settings_are_protected(self):
        """`[workspace.lints]` を緩める変更も承認ゲートに載せる。"""
        self.assertEqual(pattern_for("Cargo.toml"), "Cargo.toml")
        self.assertIsNone(pattern_for("crates/sf-app-desktop/Cargo.toml"))

    def test_product_code_is_not_protected(self):
        for path in (
            "crates/sf-app-desktop/src/main.rs",
            "crates/sf-app-core/src/lib.rs",
            "docs/ci.md",
        ):
            self.assertIsNone(pattern_for(path), path)

    def test_hits_keep_the_matching_pattern(self):
        hits = protected_hits(["AGENTS.md", "tools/ci/policy.py"])
        self.assertEqual(hits, [
            ("AGENTS.md", "AGENTS.md"),
            ("tools/ci/policy.py", "tools/ci/*"),
        ])


if __name__ == "__main__":
    unittest.main()
