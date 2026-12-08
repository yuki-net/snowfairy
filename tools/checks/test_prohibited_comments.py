"""追跡不能なメモ等の検知（tools/checks/prohibited_comments.py）のテスト。

検査自身の走査で検出されないよう、記号を含む fixture は実行時に
組み立てる（RS と HASH）。違反語だけなら素の文字列で渡せる。
"""

import tempfile
from pathlib import Path
import unittest

from tools.checks.common import ROOT
from tools.checks.prohibited_comments import (
    bare_tag,
    check_comment_body,
    check_file_lines,
    check_prohibited_comments,
    deferral_word,
    extract_comment,
    is_commented_code,
    is_full_line_comment,
)

RS = "/" * 2
HASH = "#"


class ExtractTests(unittest.TestCase):
    def test_line_comment_body(self):
        self.assertEqual(extract_comment("let x = 1; " + RS + " note", ".rs"), "note")

    def test_full_line_comment_body(self):
        self.assertEqual(extract_comment(RS + " note", ".rs"), "note")

    def test_hash_comment_body(self):
        self.assertEqual(extract_comment("x = 1 " + HASH + " note", ".py"), "note")

    def test_no_comment_is_none(self):
        self.assertIsNone(extract_comment("let x = 1;", ".rs"))
        self.assertIsNone(extract_comment("x = 1", ".py"))

    def test_shebang_is_not_comment(self):
        self.assertIsNone(extract_comment(HASH + "!/usr/bin/env python", ".py"))

    def test_url_slashes_are_not_comment(self):
        self.assertEqual(
            extract_comment('let u = "http://example"; ' + RS + " note", ".rs"), "note"
        )

    def test_full_line_detection(self):
        self.assertTrue(is_full_line_comment("  " + RS + " note", ".rs"))
        self.assertFalse(is_full_line_comment("let x = 1; " + RS + " note", ".rs"))
        self.assertTrue(is_full_line_comment("  " + HASH + " note", ".py"))


class BareTagTests(unittest.TestCase):
    def test_bare_tags_are_violations(self):
        for body in ("TODO: 直す", "fixme later", "HACK: 回避", "XXX 要確認"):
            self.assertIsNotNone(bare_tag(body), body)

    def test_issue_ref_is_allowed(self):
        self.assertIsNone(bare_tag("TODO " + HASH + "123: 直す"))
        self.assertIsNone(bare_tag("TODO(" + HASH + "123) 直す"))

    def test_plain_prose_is_clean(self):
        self.assertIsNone(bare_tag("呼び出し側は aligned を保証する"))
        self.assertIsNone(bare_tag("未完了の作業は issue で管理する方針"))


class DeferralTests(unittest.TestCase):
    def test_deferral_words_are_violations(self):
        for body, word in (
            ("一旦このままにする", "一旦"),
            ("とりあえず動く", "とりあえず"),
            ("仮対応の分岐", "仮対応"),
            ("後回しにする", "後回し"),
            ("先送りする", "先送り"),
            ("なぜか落ちる", "なぜか"),
            ("あとで対応する", "あとで対応"),
            ("将来対応する", "将来対応"),
            ("workaround for crash", "workaround"),
        ):
            self.assertEqual(deferral_word(body), word)

    def test_temporal_prose_is_clean(self):
        self.assertIsNone(deferral_word("保持している複製を合わせた後で送る"))
        self.assertIsNone(deferral_word("複数あるうちの一つを選ぶ"))
        self.assertIsNone(deferral_word("state が無い場合の代替 ID"))


class CommentedCodeTests(unittest.TestCase):
    def test_commented_code_is_violation(self):
        for body in (
            "let x: u8 = 1;",
            "fn old() {}",
            "struct Old { v: u8 }",
            "pub fn old() {}",
            "use foo::bar;",
            "return foo;",
            "import os",
            "from x import y",
            "function foo() {",
            "async function foo() {",
            "def foo():",
            "match x {",
            "if let Some(v) = x {",
            "for i in 0..n {",
            "#[derive(Debug)]",
            "} else {",
            "};",
            "Ok(v) => v,",
            "foo();",
            "budget -= 1;",
        ):
            self.assertTrue(is_commented_code(body), body)

    def test_prose_mentioning_code_is_clean(self):
        self.assertFalse(is_commented_code("pub(crate) は公開ではない"))
        self.assertFalse(is_commented_code("struct X は値を表す"))
        self.assertFalse(is_commented_code("e.g. foo(x);"))
        self.assertFalse(is_commented_code("例: foo(x) を呼ぶ"))
        self.assertFalse(is_commented_code("幅を更新;"))
        self.assertFalse(is_commented_code("with `X`. Attachment errors"))
        self.assertFalse(is_commented_code("http://example.com/abc"))
        self.assertFalse(is_commented_code(""))
        self.assertFalse(is_commented_code("値を返す"))


class FileLineTests(unittest.TestCase):
    def test_full_line_violation_reports_path_and_line(self):
        lines = ["fn main() {", RS + " TODO: 直す", "}"]
        errors = check_file_lines("a.rs", lines, ".rs")
        self.assertEqual(len(errors), 1)
        self.assertTrue(errors[0].startswith("a.rs:2: 追跡不能なメモ("))

    def test_issue_ref_line_is_clean(self):
        lines = [RS + " TODO " + HASH + "123: 直す"]
        self.assertEqual(check_file_lines("a.rs", lines, ".rs"), [])

    def test_trailing_deferral_is_violation(self):
        lines = ["let x = 1; " + RS + " あとで対応する"]
        errors = check_file_lines("a.rs", lines, ".rs")
        self.assertEqual(len(errors), 1)
        self.assertIn("残さない言い回し(", errors[0])

    def test_trailing_prose_shaped_like_code_is_clean(self):
        lines = ["let x = 1; " + RS + " match the id"]
        self.assertEqual(check_file_lines("a.rs", lines, ".rs"), [])

    def test_safety_and_tool_lines_are_skipped(self):
        lines = [
            RS + " SAFETY: aligned を呼び出し側が保証する",
            RS + " eslint-disable-next-line no-unused-vars",
            RS + " cspell:word",
        ]
        self.assertEqual(check_file_lines("a.ts", lines, ".ts"), [])

    def test_hash_comment_violation_in_python(self):
        lines = [HASH + " TODO: 直す"]
        errors = check_file_lines("a.py", lines, ".py")
        self.assertEqual(len(errors), 1)

    def test_end_to_end_tmp_tree(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "ok.rs").write_text("fn main() {}\n" + RS + " 値を返す。\n", encoding="utf-8")
            bad = "x = 1\n" + HASH + " TODO: 直す\n"
            (root / "sub").mkdir()
            (root / "sub" / "bad.py").write_text(bad, encoding="utf-8")
            (root / "vendor").mkdir()
            (root / "vendor" / "skip.rs").write_text(RS + " TODO: 外部\n", encoding="utf-8")
            errors = check_prohibited_comments(root)
            self.assertEqual(len(errors), 1)
            self.assertTrue(errors[0].startswith("sub/bad.py:2: 追跡不能なメモ("))

    def test_current_tree_passes(self):
        self.assertTrue(list(ROOT.joinpath("tools/checks").glob("*.py")))
        self.assertEqual(check_prohibited_comments(), [])


if __name__ == "__main__":
    unittest.main()
