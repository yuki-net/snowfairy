"""lint 単一入口のテスト。エンジンは差し替えて CLI の振る舞いだけを見る。"""

import io
import sys
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

from tools.ci import lint


class LintCliTests(unittest.TestCase):
    def test_fast_runs_only_static_checks(self):
        with patch.object(lint, "run_static", return_value=True) as static, \
             patch.object(lint, "run_clippy") as clippy, \
             patch.object(lint, "run_dylint") as dylint, \
             patch.object(sys, "argv", ["lint", "--fast"]), \
             redirect_stdout(io.StringIO()):
            self.assertEqual(lint.main(), 0)
        static.assert_called_once()
        clippy.assert_not_called()
        dylint.assert_not_called()

    def test_full_runs_all_engines_even_after_failure(self):
        calls = []
        with patch.object(lint, "run_static", side_effect=lambda: calls.append("static") or False), \
             patch.object(lint, "run_clippy", side_effect=lambda _quiet=False: calls.append("clippy") or True), \
             patch.object(lint, "run_dylint", side_effect=lambda _quiet=False: calls.append("dylint") or True), \
             patch.object(sys, "argv", ["lint"]), \
             redirect_stdout(io.StringIO()) as stdout:
            self.assertEqual(lint.main(), 1)
        self.assertEqual(calls, ["static", "clippy", "dylint"])
        self.assertIn("lint: static: fail", stdout.getvalue())
        self.assertIn("lint: clippy: pass", stdout.getvalue())
        self.assertIn("lint: dylint: pass", stdout.getvalue())


if __name__ == "__main__":
    unittest.main()
