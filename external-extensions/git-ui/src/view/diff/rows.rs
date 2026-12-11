#[derive(Debug, PartialEq, Eq)]
pub(super) enum DiffRow<'a> {
    /// ファイルヘッダなど、行番号を持たない行。
    Meta { text: &'a str },
    /// hunkヘッダ。`index` は patch 内の `@@ ` 行の出現順で、StageHunk の指定と一致する。
    Hunk { index: usize, header: &'a str },
    /// 追加・削除・文脈の各行。`text` は +/-/空白を含む元の行。
    Line {
        old: Option<usize>,
        new: Option<usize>,
        text: &'a str,
    },
}

/// patchを行単位へ分解し、hunkヘッダと行番号を付ける。
///
/// `index` は `patch.lines()` の `@@ ` 行を0から数えた値と一致させ、
/// `GitAction::StageHunk` の指定を従来と同じ意味に保つ。
pub(super) fn diff_rows(patch: &str) -> Vec<DiffRow<'_>> {
    let mut rows = Vec::new();
    let mut old_line = 0;
    let mut new_line = 0;
    let mut in_hunk = false;
    let mut hunk_index = 0;
    for line in patch.lines() {
        if line.starts_with("diff --git ") || line.starts_with("index ") {
            in_hunk = false;
            rows.push(DiffRow::Meta { text: line });
            continue;
        }
        if line.starts_with("@@ ") {
            if let Some((old, new)) = hunk_start(line) {
                old_line = old;
                new_line = new;
            }
            in_hunk = true;
            rows.push(DiffRow::Hunk {
                index: hunk_index,
                header: line,
            });
            hunk_index += 1;
            continue;
        }
        if !in_hunk {
            rows.push(DiffRow::Meta { text: line });
            continue;
        }
        if line.starts_with('+') {
            rows.push(DiffRow::Line {
                old: None,
                new: Some(new_line),
                text: line,
            });
            new_line += 1;
        } else if line.starts_with('-') {
            rows.push(DiffRow::Line {
                old: Some(old_line),
                new: None,
                text: line,
            });
            old_line += 1;
        } else if line.starts_with(' ') || line.is_empty() {
            rows.push(DiffRow::Line {
                old: Some(old_line),
                new: Some(new_line),
                text: line,
            });
            old_line += 1;
            new_line += 1;
        } else {
            // "\ No newline at end of file" など、行番号を持たない注記。
            rows.push(DiffRow::Meta { text: line });
        }
    }
    rows
}

/// `@@ -old,count +new,count @@` から開始行を取り出す。
fn hunk_start(header: &str) -> Option<(usize, usize)> {
    let mut fields = header.split_whitespace();
    if fields.next()? != "@@" {
        return None;
    }
    let old = hunk_start_of(fields.next()?, '-')?;
    let new = hunk_start_of(fields.next()?, '+')?;
    Some((old, new))
}

fn hunk_start_of(field: &str, sign: char) -> Option<usize> {
    field
        .strip_prefix(sign)?
        .split(',')
        .next()?
        .parse::<usize>()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "\
diff --git a/src/main.rs b/src/main.rs
index 1111111..2222222 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -3,3 +3,4 @@ fn main() {
 let a = 1;
-let b = 2;
+let b = 3;
+let c = 4;
@@ -10,2 +11,2 @@ fn other() {
 same();
-old();
+new();
";

    #[test]
    fn diff_rows_keep_patch_order_numbering_and_hunk_indices() {
        let rows = diff_rows(PATCH);
        assert!(matches!(rows[0], DiffRow::Meta { text } if text.starts_with("diff --git ")));
        assert!(matches!(&rows[1], DiffRow::Meta { text } if text.starts_with("index ")));
        assert!(matches!(&rows[4], DiffRow::Hunk { index: 0, .. }));
        assert_eq!(
            &rows[5..9],
            &[
                DiffRow::Line {
                    old: Some(3),
                    new: Some(3),
                    text: " let a = 1;",
                },
                DiffRow::Line {
                    old: Some(4),
                    new: None,
                    text: "-let b = 2;",
                },
                DiffRow::Line {
                    old: None,
                    new: Some(4),
                    text: "+let b = 3;",
                },
                DiffRow::Line {
                    old: None,
                    new: Some(5),
                    text: "+let c = 4;",
                },
            ]
        );
        assert!(matches!(&rows[9], DiffRow::Hunk { index: 1, .. }));
        assert_eq!(
            rows[10],
            DiffRow::Line {
                old: Some(10),
                new: Some(11),
                text: " same();",
            }
        );
        assert_eq!(
            rows[11],
            DiffRow::Line {
                old: Some(11),
                new: None,
                text: "-old();",
            }
        );
        assert_eq!(
            rows[12],
            DiffRow::Line {
                old: None,
                new: Some(12),
                text: "+new();",
            }
        );
    }

    #[test]
    fn hunk_indices_match_the_enumeration_used_for_stage_hunk() {
        let expected = PATCH
            .lines()
            .filter(|line| line.starts_with("@@ "))
            .enumerate()
            .collect::<Vec<_>>();
        let actual = diff_rows(PATCH)
            .into_iter()
            .filter_map(|row| match row {
                DiffRow::Hunk { index, header } => Some((index, header)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(actual, expected);
    }

    #[test]
    fn hunk_header_and_single_line_counts_are_parsed() {
        assert_eq!(hunk_start("@@ -3,3 +4,4 @@ fn main() {"), Some((3, 4)));
        assert_eq!(hunk_start("@@ -10 +11 @@"), Some((10, 11)));
        assert_eq!(hunk_start("@@ -0,0 +1,2 @@"), Some((0, 1)));
        assert_eq!(hunk_start("not a hunk"), None);
    }

    #[test]
    fn no_newline_marker_and_trailing_lines_stay_readable() {
        let rows = diff_rows("@@ -1,1 +1,1 @@\n-a\n\\ No newline at end of file\n+b");
        assert_eq!(
            rows,
            vec![
                DiffRow::Hunk {
                    index: 0,
                    header: "@@ -1,1 +1,1 @@",
                },
                DiffRow::Line {
                    old: Some(1),
                    new: None,
                    text: "-a",
                },
                DiffRow::Meta {
                    text: "\\ No newline at end of file",
                },
                DiffRow::Line {
                    old: None,
                    new: Some(1),
                    text: "+b",
                },
            ]
        );
    }
}
