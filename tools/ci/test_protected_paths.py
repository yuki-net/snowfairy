"""保護パス判定（tools/ci/protected_paths.py）のテスト。

通知対象を必要な範囲に限定し、対象外の path を誤って通知しないことを確認する。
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
            ".github/CODEOWNERS",
            "tools/release/publish.py",
            "AGENTS.md",
            "crates/sf-app-shell/AGENTS.md",
        ]
        self.assertEqual(len(protected_hits(paths)), len(paths))

    def test_workspace_lint_settings_are_protected(self):
        """`[workspace.lints]` の変更も通知対象にする。"""
        self.assertEqual(pattern_for("Cargo.toml"), "Cargo.toml")
        self.assertIsNone(pattern_for("crates/sf-app-desktop/Cargo.toml"))

    def test_agents_pattern_covers_root_and_nested_directories(self):
        self.assertEqual(pattern_for("AGENTS.md"), "AGENTS.md")
        self.assertEqual(pattern_for("crates/sf-app-shell/AGENTS.md"), "*/AGENTS.md")
        self.assertEqual(pattern_for("crates/sf-app-shell/src/AGENTS.md"), "*/AGENTS.md")

    def test_changes_outside_the_minimal_scope_are_not_protected(self):
        for path in (
            "crates/sf-app-desktop/src/main.rs",
            "crates/sf-app-core/src/lib.rs",
            "crates/sf-protocol/src/lib.rs",
            "crates/sf-extension-api/src/lib.rs",
            "docs/ci.md",
            "LICENSE",
            "SECURITY.md",
            "CONTRIBUTING.md",
            ".github/ISSUE_TEMPLATE/bug_report.md",
            ".github/dependabot.yml",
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
