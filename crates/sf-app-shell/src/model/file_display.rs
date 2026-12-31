use std::path::Path;

use sf_protocol::language::{LanguageId, LanguageRegistry};
use sf_protocol::workspace::FileEntryKind;

use sf_ui_kit::components::FileIconId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileDisplayInfo {
    pub icon: FileIconId,
    pub language: Option<LanguageId>,
}

pub fn display_info(
    path: &Path,
    kind: FileEntryKind,
    languages: &LanguageRegistry,
) -> FileDisplayInfo {
    if kind == FileEntryKind::Directory {
        return FileDisplayInfo {
            icon: FileIconId::TextAlignStart,
            language: None,
        };
    }

    let language = languages.detect_path(path);
    FileDisplayInfo {
        icon: file_icon_for_path(path),
        language,
    }
}

fn file_icon_for_path(path: &Path) -> FileIconId {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if name.ends_with(".js") || name.ends_with(".jsx") {
        FileIconId::Javascript
    } else if name.ends_with(".ts") || name.ends_with(".tsx") {
        FileIconId::Typescript
    } else if name.ends_with(".md") || name.ends_with(".markdown") {
        FileIconId::Markdown
    } else if name.ends_with(".xml") {
        FileIconId::Xml
    } else if name.ends_with(".kt") || name.ends_with(".kts") {
        FileIconId::Kotlin
    } else if name.ends_with(".ps1") || name.ends_with(".psm1") || name.ends_with(".psd1") {
        FileIconId::Powershell
    } else if name.ends_with(".toml") {
        FileIconId::Toml
    } else {
        FileIconId::TextAlignStart
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_icons_override_fallback_only_when_available() {
        let languages = LanguageRegistry::bundled();
        for (path, expected) in [
            ("component.jsx", FileIconId::Javascript),
            ("component.tsx", FileIconId::Typescript),
            (".coderabbit.yaml", FileIconId::TextAlignStart),
            ("main.rs", FileIconId::TextAlignStart),
            ("unknown.ext", FileIconId::TextAlignStart),
        ] {
            assert_eq!(
                display_info(Path::new(path), FileEntryKind::File, &languages).icon,
                expected,
                "{path}"
            );
        }
        assert!(
            display_info(
                Path::new(".coderabbit.yaml"),
                FileEntryKind::File,
                &languages
            )
            .language
            .is_some()
        );
    }

    #[test]
    fn directories_and_unknown_files_use_fallback_icons() {
        let languages = LanguageRegistry::bundled();
        assert_eq!(
            display_info(Path::new("src"), FileEntryKind::Directory, &languages).icon,
            FileIconId::TextAlignStart
        );
        assert_eq!(
            display_info(Path::new("LICENSE"), FileEntryKind::File, &languages).icon,
            FileIconId::TextAlignStart
        );
    }
}
