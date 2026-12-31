use gpui::Rgba;
use serde::Deserialize;

use sf_protocol::extension_ui::ThemeId;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ThemeAppearance {
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeColors {
    pub surface_canvas: Rgba,
    pub surface_panel: Rgba,
    pub surface_raised: Rgba,
    pub surface_floating: Rgba,
    pub surface_hover: Rgba,
    pub surface_selected: Rgba,
    pub surface_pressed: Rgba,
    pub surface_disabled: Rgba,
    pub border_default: Rgba,
    pub border_floating: Rgba,
    pub border_disabled: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_tertiary: Rgba,
    pub text_disabled: Rgba,
    pub accent_base: Rgba,
    pub accent_text: Rgba,
    pub accent_subtle: Rgba,
    pub accent_on_accent: Rgba,
    pub focus_outline: Rgba,
    pub selection_row: Rgba,
    pub selection_editor: Rgba,
    pub selection_search: Rgba,
    pub shadow_menu: Rgba,
    pub shadow_popover: Rgba,
    pub status_positive_background: Rgba,
    pub status_positive_text: Rgba,
    pub status_warning_background: Rgba,
    pub status_warning_text: Rgba,
    pub status_info_background: Rgba,
    pub status_info_text: Rgba,
    pub status_danger_background: Rgba,
    pub status_danger_text: Rgba,
    pub scrollbar_thumb: Rgba,
    pub scrollbar_thumb_hover: Rgba,
    pub terminal_foreground: Rgba,
    pub terminal_background: Rgba,
    pub terminal_ansi_black: Rgba,
    pub terminal_ansi_red: Rgba,
    pub terminal_ansi_green: Rgba,
    pub terminal_ansi_yellow: Rgba,
    pub terminal_ansi_blue: Rgba,
    pub terminal_ansi_magenta: Rgba,
    pub terminal_ansi_cyan: Rgba,
    pub terminal_ansi_white: Rgba,
    pub terminal_ansi_bright_black: Rgba,
    pub terminal_ansi_bright_red: Rgba,
    pub terminal_ansi_bright_green: Rgba,
    pub terminal_ansi_bright_yellow: Rgba,
    pub terminal_ansi_bright_blue: Rgba,
    pub terminal_ansi_bright_magenta: Rgba,
    pub terminal_ansi_bright_cyan: Rgba,
    pub terminal_ansi_bright_white: Rgba,
    pub diff_added_background: Rgba,
    pub diff_added_text: Rgba,
    pub diff_removed_background: Rgba,
    pub diff_removed_text: Rgba,
    pub diff_conflict: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThemeDefinition {
    pub id: ThemeId,
    pub name: String,
    pub colors: ThemeColors,
    pub appearance: ThemeAppearance,
}

impl ThemeDefinition {
    pub fn new(id: impl Into<ThemeId>, colors: ThemeColors) -> Self {
        let id = id.into();
        Self {
            name: id.as_str().to_owned(),
            id,
            appearance: ThemeAppearance::from_colors(&colors),
            colors,
        }
    }

    pub fn named(id: impl Into<ThemeId>, name: impl Into<String>, colors: ThemeColors) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            appearance: ThemeAppearance::from_colors(&colors),
            colors,
        }
    }

    pub fn with_appearance(mut self, appearance: ThemeAppearance) -> Self {
        self.appearance = appearance;
        self
    }

    pub fn from_json(source: &str) -> Result<Self, String> {
        let file: ThemeFile = serde_json::from_str(source)
            .map_err(|error| format!("theme JSON parse failed: {error}"))?;
        if file.version != 1 {
            return Err(format!("unsupported theme version: {}", file.version));
        }
        if file.id.trim().is_empty() {
            return Err("theme id must not be empty".to_owned());
        }
        if file.name.trim().is_empty() {
            return Err("theme name must not be empty".to_owned());
        }
        let colors = file.colors.try_into()?;
        Ok(Self {
            id: file.id.into(),
            name: file.name,
            appearance: file
                .appearance
                .unwrap_or_else(|| ThemeAppearance::from_colors(&colors)),
            colors,
        })
    }
}

#[derive(Debug, Deserialize)]
struct ThemeFile {
    version: u32,
    id: String,
    name: String,
    #[serde(default)]
    appearance: Option<ThemeAppearance>,
    colors: ThemeColorsFile,
}

impl ThemeAppearance {
    fn from_colors(colors: &ThemeColors) -> Self {
        let luminance = 0.2126 * colors.surface_canvas.r
            + 0.7152 * colors.surface_canvas.g
            + 0.0722 * colors.surface_canvas.b;
        if luminance > 0.5 {
            Self::Light
        } else {
            Self::Dark
        }
    }
}

#[derive(Debug, Deserialize)]
struct ThemeColorsFile {
    surface_canvas: String,
    surface_panel: String,
    surface_raised: String,
    surface_floating: String,
    surface_hover: String,
    surface_selected: String,
    surface_pressed: String,
    surface_disabled: String,
    border_default: String,
    border_floating: String,
    border_disabled: String,
    text_primary: String,
    text_secondary: String,
    text_tertiary: String,
    text_disabled: String,
    accent_base: String,
    accent_text: String,
    accent_subtle: String,
    accent_on_accent: String,
    focus_outline: String,
    selection_row: String,
    selection_editor: String,
    selection_search: String,
    shadow_menu: String,
    shadow_popover: String,
    status_positive_background: String,
    status_positive_text: String,
    status_warning_background: String,
    status_warning_text: String,
    status_info_background: String,
    status_info_text: String,
    status_danger_background: String,
    status_danger_text: String,
    scrollbar_thumb: String,
    scrollbar_thumb_hover: String,
    terminal_foreground: String,
    terminal_background: String,
    terminal_ansi_black: String,
    terminal_ansi_red: String,
    terminal_ansi_green: String,
    terminal_ansi_yellow: String,
    terminal_ansi_blue: String,
    terminal_ansi_magenta: String,
    terminal_ansi_cyan: String,
    terminal_ansi_white: String,
    terminal_ansi_bright_black: String,
    terminal_ansi_bright_red: String,
    terminal_ansi_bright_green: String,
    terminal_ansi_bright_yellow: String,
    terminal_ansi_bright_blue: String,
    terminal_ansi_bright_magenta: String,
    terminal_ansi_bright_cyan: String,
    terminal_ansi_bright_white: String,
    diff_added_background: String,
    diff_added_text: String,
    diff_removed_background: String,
    diff_removed_text: String,
    diff_conflict: String,
}

impl TryFrom<ThemeColorsFile> for ThemeColors {
    type Error = String;

    fn try_from(file: ThemeColorsFile) -> Result<Self, Self::Error> {
        macro_rules! color {
            ($field:ident) => {
                parse_color(stringify!($field), &file.$field)?
            };
        }

        Ok(Self {
            surface_canvas: color!(surface_canvas),
            surface_panel: color!(surface_panel),
            surface_raised: color!(surface_raised),
            surface_floating: color!(surface_floating),
            surface_hover: color!(surface_hover),
            surface_selected: color!(surface_selected),
            surface_pressed: color!(surface_pressed),
            surface_disabled: color!(surface_disabled),
            border_default: color!(border_default),
            border_floating: color!(border_floating),
            border_disabled: color!(border_disabled),
            text_primary: color!(text_primary),
            text_secondary: color!(text_secondary),
            text_tertiary: color!(text_tertiary),
            text_disabled: color!(text_disabled),
            accent_base: color!(accent_base),
            accent_text: color!(accent_text),
            accent_subtle: color!(accent_subtle),
            accent_on_accent: color!(accent_on_accent),
            focus_outline: color!(focus_outline),
            selection_row: color!(selection_row),
            selection_editor: color!(selection_editor),
            selection_search: color!(selection_search),
            shadow_menu: color!(shadow_menu),
            shadow_popover: color!(shadow_popover),
            status_positive_background: color!(status_positive_background),
            status_positive_text: color!(status_positive_text),
            status_warning_background: color!(status_warning_background),
            status_warning_text: color!(status_warning_text),
            status_info_background: color!(status_info_background),
            status_info_text: color!(status_info_text),
            status_danger_background: color!(status_danger_background),
            status_danger_text: color!(status_danger_text),
            scrollbar_thumb: color!(scrollbar_thumb),
            scrollbar_thumb_hover: color!(scrollbar_thumb_hover),
            terminal_foreground: color!(terminal_foreground),
            terminal_background: color!(terminal_background),
            terminal_ansi_black: color!(terminal_ansi_black),
            terminal_ansi_red: color!(terminal_ansi_red),
            terminal_ansi_green: color!(terminal_ansi_green),
            terminal_ansi_yellow: color!(terminal_ansi_yellow),
            terminal_ansi_blue: color!(terminal_ansi_blue),
            terminal_ansi_magenta: color!(terminal_ansi_magenta),
            terminal_ansi_cyan: color!(terminal_ansi_cyan),
            terminal_ansi_white: color!(terminal_ansi_white),
            terminal_ansi_bright_black: color!(terminal_ansi_bright_black),
            terminal_ansi_bright_red: color!(terminal_ansi_bright_red),
            terminal_ansi_bright_green: color!(terminal_ansi_bright_green),
            terminal_ansi_bright_yellow: color!(terminal_ansi_bright_yellow),
            terminal_ansi_bright_blue: color!(terminal_ansi_bright_blue),
            terminal_ansi_bright_magenta: color!(terminal_ansi_bright_magenta),
            terminal_ansi_bright_cyan: color!(terminal_ansi_bright_cyan),
            terminal_ansi_bright_white: color!(terminal_ansi_bright_white),
            diff_added_background: color!(diff_added_background),
            diff_added_text: color!(diff_added_text),
            diff_removed_background: color!(diff_removed_background),
            diff_removed_text: color!(diff_removed_text),
            diff_conflict: color!(diff_conflict),
        })
    }
}

pub(super) fn parse_color(name: &str, value: &str) -> Result<Rgba, String> {
    let hex = value
        .strip_prefix('#')
        .ok_or_else(|| format!("{name} must start with '#'"))?;
    if hex.len() != 6 && hex.len() != 8 {
        return Err(format!("{name} must contain 6 or 8 hex digits"));
    }
    let mut raw = u32::from_str_radix(hex, 16)
        .map_err(|error| format!("{name} is not a valid color: {error}"))?;
    if hex.len() == 6 {
        raw = (raw << 8) | 0xff;
    }
    Ok(gpui::rgba(raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rgb_and_rgba_colors() {
        assert_eq!(
            parse_color("rgb", "#123456").unwrap(),
            gpui::rgba(0x123456ff)
        );
        assert_eq!(
            parse_color("rgba", "#12345678").unwrap(),
            gpui::rgba(0x12345678)
        );
    }

    #[test]
    fn rejects_invalid_theme_color() {
        assert!(parse_color("accent", "123456").is_err());
        assert!(parse_color("accent", "#12345").is_err());
        assert!(parse_color("accent", "#gggggg").is_err());
    }

    #[test]
    fn parses_bundled_theme_and_rejects_unknown_version() {
        let source = include_str!("../../../assets/themes/dark.json");
        let definition = ThemeDefinition::from_json(source).unwrap();
        assert_eq!(definition.id.as_str(), "snowfairy.dark");
        assert_eq!(definition.name, "Dark");
        assert_eq!(definition.appearance, ThemeAppearance::Dark);

        let light =
            ThemeDefinition::from_json(include_str!("../../../assets/themes/white.json")).unwrap();
        assert_eq!(light.appearance, ThemeAppearance::Light);

        let invalid = source.replace(r#""version": 1"#, r#""version": 2"#);
        assert!(ThemeDefinition::from_json(&invalid).is_err());
    }
}
