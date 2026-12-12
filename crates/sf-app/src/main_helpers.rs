use std::path::{Path, PathBuf};

pub(super) fn connection_hint(error: &dyn std::fmt::Display) -> String {
    let error = error.to_string();
    // credential が失効・期限切れの場合は、Owner が発行した招待を開き直して再ペアリングする。
    if error.contains("認証が拒否") || error.contains("UNAUTHORIZED") {
        format!("{error}（Host の招待 URL を開き直して再ペアリングしてください）")
    } else {
        error
    }
}

pub(super) fn option_index(arguments: &[std::ffi::OsString], name: &str) -> Option<usize> {
    arguments.iter().rposition(|value| value == name)
}

pub(super) fn same_workspace(left: &Path, right: &Path) -> bool {
    let normalize = |path: &Path| -> PathBuf {
        if let Ok(canonical) = std::fs::canonicalize(path) {
            return canonical;
        }
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|directory| directory.join(path))
                .unwrap_or_else(|_| path.to_path_buf())
        }
    };
    let left = normalize(left);
    let right = normalize(right);
    #[cfg(windows)]
    {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

#[cfg(test)]
mod tests {
    use super::{connection_hint, option_index, same_workspace};
    use std::ffi::OsString;
    use std::path::Path;

    #[test]
    pub(super) fn connection_hint_mentions_repairing_for_auth_rejection() {
        assert!(
            connection_hint(&"Hostの認証が拒否されました")
                .contains("招待 URL を開き直して再ペアリング")
        );
        assert_eq!(connection_hint(&"別のエラー"), "別のエラー");
    }

    #[test]
    fn repeated_workspace_options_use_the_last_value() {
        let arguments = [
            "snowfairy",
            "--workspace",
            "default-workspace",
            "--workspace",
            "explicit-workspace",
        ]
        .map(OsString::from);
        assert_eq!(option_index(&arguments, "--workspace"), Some(3));
    }

    #[test]
    fn relative_and_absolute_workspace_paths_are_equivalent() {
        let current = std::env::current_dir().expect("current directory");
        assert!(same_workspace(Path::new("."), &current));
    }

    #[test]
    fn different_workspace_paths_are_not_equivalent() {
        let first = tempfile::tempdir().expect("first workspace");
        let second = tempfile::tempdir().expect("second workspace");
        assert!(!same_workspace(first.path(), second.path()));
    }
}
