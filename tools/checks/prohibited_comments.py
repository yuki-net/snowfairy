"""追跡不能なメモ・残さない言い回し・コメントアウトされたコードの検知。

残すコメントは安全根拠（SAFETY 等）・lint 抑制理由・ツール制御指示のみ。
それ以外の説明は型・定数・テスト名・構造で表す。期限付きの回避は
追跡可能な issue と解除条件を書く（AGENTS.md の統一基準）。

検知対象:
- issue 番号の無い TODO / FIXME / HACK / XXX（番号は `#` に続く数字で添える）
- 残さない言い回し（一旦・とりあえず・仮対応等・後回し・先送り・
  なぜか・取り急ぎ・あとで対応系・将来対応系・workaround）。
  時間経過の散文（「〜の後で」）や「〜のうち」と読める語は誤検出の
  ため対象外にし、既存の散文は後続の一括削除で消す。
- 全行コメントのうち、宣言・束縛・制御などのコード形状を持つ行。
  日本語を含む行は散文のコード言及と区別できないため対象外にする。

走査しないのは生成物・外部コード（`FILE_LENGTH_SKIP` に準じる）と
ツール制御指示（rustfmt・eslint 等）・SAFETY 根拠の行。ブロック
コメントと Python の docstring は行コメントに直してから残す運用に
合わせ、走査対象外にする。

直し方: 違反行のコメントを消す。残す判断は issue 番号を添えて
書き直す。履歴は git にあるため、コメントアウトは復活させずに消す。
"""

import os
import re
from pathlib import Path

from tools.checks.common import ROOT

# 走査しないディレクトリ（生成物・外部コード）。file_length と同じ扱い。
PROHIBITED_COMMENT_SKIP = {"target", "vendor", "node_modules", ".git", "dist", ".ci"}
# 走査するコードの拡張子。CSS・HTML・Markdown は散文のため対象外。
PROHIBITED_COMMENT_SUFFIXES = (".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".py")
# 日本語（漢字・ひらがな・カタカナ）を含む行は散文とみなす。
CJK = re.compile(r"[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]")
# 追跡不能なメモ。issue 参照（`#123`）が同じコメントにあれば許す。
BARE_TAG = re.compile(r"\b(?:TODO|FIXME|HACK|XXX)\b", re.IGNORECASE)
ISSUE_REF = re.compile(r"#\d")
# 残さない言い回し。時間経過の散文とぶつかる語は入れない。
DEFERRAL = re.compile(
    r"一旦|いったん|とりあえず|取り敢えず|取りあえず|取り急ぎ"
    r"|仮対応|仮実装|仮置き|仮決め|後回し|先送り|なぜか|何故か"
    r"|あとで(?:対応|修正|削除|直す|治す|検討|実装|やる)"
    r"|将来(?:的には|は|の)?(?:対応|削除|変更|修正|改善|実装|検討|予定)"
    r"|workaround",
    re.IGNORECASE,
)
# 残してよい行（安全根拠・ツール制御指示）。行全体を走査対象外にする。
ALLOW_COMMENT = re.compile(
    r"SAFETY|Safety|rustfmt|eslint-disable|prettier-ignore|cspell|spell-checker"
    r"|noqa|type:\s*ignore|deno-lint-ignore|biome-ignore|NOSONAR|fmt::skip"
    r"|istanbul|sonar|pragma|go:generate"
)
# 散文の書き出し（例示・参照）。コード形状の判定から外す。
PROSE_LEAD = re.compile(
    r"^(?:e\.g\.|i\.e\.|例[:：]?|注[:：]?|注意[:：]?|NOTE\b|Note\b|[Ss]ee\b|cf\.)"
)
# 宣言・束縛など散文では始まらない形状。
CODE_DECL = re.compile(
    r"^(?:fn|struct|enum|trait|type|mod|impl|const|static)\s+\w"
    r"|^let\s+(?:mut\s+)?\w+\s*[:=]"
    r"|^pub(?:\([^)]*\))?\s+(?:fn|struct|enum|mod|const|static|trait|type|use)\b"
    r"|^use\s+[\w:{*]+\s*(?:::|;|$)"
    r"|^return(?:\s*;|\s+\S.*;|\s*$)"
    r"|^import\s+\S+(?:\s+from\b|;|::|$)"
    r"|^from\s+\S+\s+import\b"
    r"|^export\s+(?:default|const|let|function|class|async|\{)"
    r"|^class\s+\w+\s*[{:(]"
    r"|^async\s+def\s+\w+\s*\(|^def\s+\w+\s*\("
    r"|^(?:async\s+)?function(?:\s+\w+)?\s*\("
    r"|^async\s+(?:fn|move|function|def)\b"
    r"|^await\s+\S*[.(;]"
    r"|^self\."
    r"|^@\w+"
    r"|^#\["
)
# 制御構文など、閉じ記号を伴うときだけコードとみなす形状。
CODE_BLOCK = re.compile(
    r"^(?:if|for|while)\b.*[{;:]\s*$"
    r"|^match\s+\S"
    r"|^loop\s*\{"
    r"|^else\s*[{:]\s*$|^elif\s+|^except\b.*:\s*$|^finally\s*[{:]\s*$|^try\s*[{:]\s*$"
    r"|^with\s+\S+\s*:"
)
# `;` で終わり、呼び出し・代入・パスを含む ASCII の行。
CODE_TAIL = re.compile(r"[()=]|::|->")


def extract_comment(line, suffix):
    """行コメントの本文を返す。コメントが無ければ None。"""
    if suffix == ".py":
        index = line.find("#")
        if index < 0:
            return None
        body = line[index + 1 :].strip()
        if body.startswith(("!", "/")):
            return None
        return body
    match = re.search(r"(?<!:)//", line)
    if match is None:
        return None
    return line[match.end() :].strip()


def is_full_line_comment(line, suffix):
    """行全体がコメントか。コメントアウト判定はこの行だけに行う。"""
    stripped = line.strip()
    if suffix == ".py":
        return stripped.startswith("#") and not stripped.startswith(("#!", "#/"))
    return stripped.startswith("//")


def bare_tag(body):
    """issue 参照の無い TODO 等があれば、その語を返す。"""
    match = BARE_TAG.search(body)
    if match is None or ISSUE_REF.search(body):
        return None
    return match.group(0)


def deferral_word(body):
    """残さない言い回しがあれば、その語を返す。"""
    match = DEFERRAL.search(body)
    return match.group(0) if match else None


def is_commented_code(body):
    """コメントアウトされたコードらしいか。"""
    if not body or CJK.search(body) or PROSE_LEAD.match(body):
        return False
    if CODE_DECL.search(body) or CODE_BLOCK.search(body):
        return True
    if "=>" in body and body.isascii() and re.search(r"[{;,()}]", body):
        return True
    if body.startswith(("{", "}")) and re.match(r"^[{}][;,]?\s*$", body):
        return True
    if re.match(r"^\}\s*else\b", body):
        return True
    return (
        body.endswith(";")
        and body.isascii()
        and bool(CODE_TAIL.search(body))
        and not body.startswith(("-", "=", ">", "<", "*", "/"))
    )


def check_comment_body(body, full_line=True):
    """違反があれば (種別, 直し方) を返す。無ければ None。

    末尾コメント（`code; // note`）の散文はコード形状と区別しにくい
    ため、コード形状の判定は全行コメントだけに行う。追跡不能なメモと
    残さない言い回しはどちらにも出す。
    """
    tag = bare_tag(body)
    if tag is not None:
        return (f"追跡不能なメモ({tag})", "Issue 番号を添えるか、コメントを消す（例: TODO #123）")
    word = deferral_word(body)
    if word is not None:
        return (f"残さない言い回し({word})", "言い換えずに消し、残す判断は Issue 番号付きで書く")
    if not full_line:
        return None
    if is_commented_code(body):
        return ("コメントアウトされたコード", "履歴は git にあるため、復活させずに消す")
    return None


def check_file_lines(path, lines, suffix):
    """1 ファイルの違反を列挙する。"""
    errors = []
    for number, line in enumerate(lines, 1):
        body = extract_comment(line, suffix)
        if body is None or ALLOW_COMMENT.search(line):
            continue
        found = check_comment_body(body, is_full_line_comment(line, suffix))
        if found is None:
            continue
        kind, remedy = found
        excerpt = body if len(body) <= 60 else body[:57] + "..."
        errors.append(f"{path}:{number}: {kind}を消す（{remedy}）: {excerpt}")
    return errors


def iter_target_files(root=ROOT):
    """走査対象のコードファイルを列挙する。"""
    for directory, dirnames, filenames in os.walk(root):
        dirnames[:] = [name for name in dirnames if name not in PROHIBITED_COMMENT_SKIP]
        for name in filenames:
            if not name.endswith(PROHIBITED_COMMENT_SUFFIXES):
                continue
            path = Path(directory) / name
            yield path.relative_to(root).as_posix(), path


def check_prohibited_comments(root=ROOT):
    """追跡不能なメモ・残さない言い回し・コメントアウトを列挙する。"""
    errors = []
    for relative, path in sorted(iter_target_files(root)):
        lines = path.read_text(encoding="utf-8").splitlines()
        errors.extend(check_file_lines(relative, lines, path.suffix))
    return errors
