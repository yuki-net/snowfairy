"""git_extensions route と extensions route の分離（#578）。

route を分けた目的は、Git 拡張の検証を sf-app（GPUI）のフルビルドから
切り離すこと。step を元へ戻すと目的が消えるため、コマンド列で固定する。
"""

import unittest

from tools.ci.routes import extensions, git_extensions

# これらを Git route がビルドすると、本体アプリのフルビルドに引きずられる。
DESKTOP_CRATES = (
    "sf-app", "sf-app-extensions", "sf-editor", "sf-files", "sf-terminal", "sf-workspace",
    "gpui",
)


class GitExtensionsRouteTests(unittest.TestCase):
    def test_route_does_not_build_desktop_crates(self):
        for step in git_extensions.ROUTE.steps:
            command = " ".join(step.command)
            for crate in DESKTOP_CRATES:
                self.assertNotIn(crate, command, step.name)

    def test_extensions_route_has_no_git_extension_steps(self):
        for step in extensions.ROUTE.steps:
            self.assertNotIn("ext-git", " ".join(step.command), step.name)

    def test_fixture_steps_always_run(self):
        """fixture を作る step は paths で絞らない（e2e だけが選ばれても欠けない）。"""
        for name in ("Build git extension native image", "Build extension host"):
            step = next(step for step in git_extensions.ROUTE.steps if step.name == name)
            self.assertEqual(step.paths, (), name)

    def test_e2e_requires_the_native_fixture(self):
        """fixture の欠落を skip にすると、route が緑でも実 git を実行していない。"""
        e2e = [step for step in git_extensions.ROUTE.steps if "e2e" in step.name]
        self.assertEqual(len(e2e), 1)
        self.assertEqual(e2e[0].env["LAPIS_REQUIRE_GIT_FIXTURE"], "1")
        self.assertIn("LAPIS_GIT_EXTENSION_DLL", e2e[0].env)
        self.assertIn("LAPIS_DEV_EXTENSION_HOST", e2e[0].env)


if __name__ == "__main__":
    unittest.main()
