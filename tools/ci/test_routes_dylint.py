"""dylint route（tools/ci/routes/dylint.py）の固定値を検査する。

ルールの実装・登録・カタログの一致は別リポジトリ sf-lints が持つ（`tests/catalog.rs` と
`lib.rs` の登録）。本体のテストは、取り込み先が動く形で固定されていることと、route の入力が
壊れていないことだけを見る。sf-lints の内容は手元に無いため読まない。
"""

import re
import unittest

from tools.ci.routes import dylint as route


class DylintRouteTests(unittest.TestCase):
    def test_library_is_pinned_to_a_release_tag(self):
        """取り込み先は動く枝ではなく release tag に固定する。"""
        self.assertRegex(route.LIBRARY_TAG, r"^v\d+\.\d+\.\d+$")
        self.assertTrue(route.LIBRARY_GIT.startswith("https://github.com/yuki-net/"))

    def test_run_step_fetches_the_pinned_library(self):
        step = next(step for step in route.ROUTE.steps if step.name == "Run dylint")
        self.assertIn("--git", step.command)
        self.assertEqual(step.command[step.command.index("--git") + 1], route.LIBRARY_GIT)
        self.assertEqual(step.command[step.command.index("--tag") + 1], route.LIBRARY_TAG)
        self.assertEqual(step.command[step.command.index("--pattern") + 1], "crates/sf-dylint")

    def test_every_rule_is_kebab_case_and_fails_the_build(self):
        """CI で落とす対象（`RULES`）は lint 名（kebab-case）で、空にしない。"""
        self.assertTrue(route.RULES)
        for rule in route.RULES:
            self.assertRegex(rule, r"^[a-z]+(-[a-z]+)*$")
        self.assertEqual(len(set(route.RULES)), len(route.RULES))

    def test_version_and_toolchain_are_pinned(self):
        self.assertRegex(route.VERSION, r"^\d+\.\d+\.\d+$")
        self.assertRegex(route.TOOLCHAIN, r"^nightly-\d{4}-\d{2}-\d{2}$")
        self.assertIn("rustc-dev", route.ROUTE.rust_components)


if __name__ == "__main__":
    unittest.main()
