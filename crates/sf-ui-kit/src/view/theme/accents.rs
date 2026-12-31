use gpui::Rgba;

use super::definition::parse_color;
use super::definition::{ThemeAppearance, ThemeColors};

pub const DEFAULT_ACCENT_ID: &str = "main";

#[derive(Clone, Debug, PartialEq)]
pub struct AccentSlots {
    pub base: Rgba,
    pub text: Rgba,
    pub subtle: Rgba,
    pub on_accent: Rgba,
    pub focus_outline: Rgba,
    pub selection_editor: Rgba,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccentPreset {
    pub id: String,
    pub label: String,
    pub dark: AccentSlots,
    pub white: AccentSlots,
}

impl AccentPreset {
    pub fn slots(&self, appearance: ThemeAppearance) -> &AccentSlots {
        match appearance {
            ThemeAppearance::Light => &self.white,
            ThemeAppearance::Dark => &self.dark,
        }
    }
}

pub fn apply_accent(colors: &mut ThemeColors, preset: &AccentPreset, appearance: ThemeAppearance) {
    let slots = preset.slots(appearance);
    colors.accent_base = slots.base;
    colors.accent_text = slots.text;
    colors.accent_subtle = slots.subtle;
    colors.accent_on_accent = slots.on_accent;
    colors.focus_outline = slots.focus_outline;
    colors.selection_editor = slots.selection_editor;
}

struct SlotsFile {
    base: &'static str,
    text: &'static str,
    subtle: &'static str,
    on_accent: &'static str,
    focus_outline: &'static str,
    selection_editor: &'static str,
}

struct AccentFile {
    id: &'static str,
    label: &'static str,
    dark: SlotsFile,
    white: SlotsFile,
}

fn parse_slots(slots: SlotsFile) -> AccentSlots {
    AccentSlots {
        base: parse_color("accent.base", slots.base).expect("built-in accent color"),
        text: parse_color("accent.text", slots.text).expect("built-in accent color"),
        subtle: parse_color("accent.subtle", slots.subtle).expect("built-in accent color"),
        on_accent: parse_color("accent.on_accent", slots.on_accent).expect("built-in accent color"),
        focus_outline: parse_color("accent.focus_outline", slots.focus_outline)
            .expect("built-in accent color"),
        selection_editor: parse_color("accent.selection_editor", slots.selection_editor)
            .expect("built-in accent color"),
    }
}

pub fn builtin_accents() -> Vec<AccentPreset> {
    const ACCENTS: [AccentFile; 8] = [
        AccentFile {
            id: "main",
            label: "Main",
            dark: SlotsFile {
                base: "#f5a623",
                text: "#f5a623",
                subtle: "#33250e",
                on_accent: "#111111",
                focus_outline: "#f5a623",
                selection_editor: "#f5a62366",
            },
            white: SlotsFile {
                base: "#f5a623",
                text: "#936415",
                subtle: "#f4ecde",
                on_accent: "#111111",
                focus_outline: "#936415",
                selection_editor: "#f5a62333",
            },
        },
        AccentFile {
            id: "green",
            label: "Green",
            dark: SlotsFile {
                base: "#22a06b",
                text: "#22a06b",
                subtle: "#0e241b",
                on_accent: "#111111",
                focus_outline: "#22a06b",
                selection_editor: "#22a06b66",
            },
            white: SlotsFile {
                base: "#22a06b",
                text: "#1b8056",
                subtle: "#dbebe6",
                on_accent: "#111111",
                focus_outline: "#1b8056",
                selection_editor: "#22a06b33",
            },
        },
        AccentFile {
            id: "teal",
            label: "Teal",
            dark: SlotsFile {
                base: "#14b8a6",
                text: "#14b8a6",
                subtle: "#0b2925",
                on_accent: "#111111",
                focus_outline: "#14b8a6",
                selection_editor: "#14b8a666",
            },
            white: SlotsFile {
                base: "#14b8a6",
                text: "#0d786c",
                subtle: "#d9eeed",
                on_accent: "#111111",
                focus_outline: "#0d786c",
                selection_editor: "#14b8a633",
            },
        },
        AccentFile {
            id: "blue",
            label: "Blue",
            dark: SlotsFile {
                base: "#3b82f6",
                text: "#3b82f6",
                subtle: "#121f34",
                on_accent: "#111111",
                focus_outline: "#3b82f6",
                selection_editor: "#3b82f666",
            },
            white: SlotsFile {
                base: "#3b82f6",
                text: "#2f68c5",
                subtle: "#dee7f7",
                on_accent: "#111111",
                focus_outline: "#2f68c5",
                selection_editor: "#3b82f633",
            },
        },
        AccentFile {
            id: "violet",
            label: "Violet",
            dark: SlotsFile {
                base: "#7a7df5",
                text: "#7a7df5",
                subtle: "#1d1e33",
                on_accent: "#111111",
                focus_outline: "#7a7df5",
                selection_editor: "#7a7df566",
            },
            white: SlotsFile {
                base: "#7a7df5",
                text: "#6264c4",
                subtle: "#e5e7f7",
                on_accent: "#111111",
                focus_outline: "#6264c4",
                selection_editor: "#7a7df533",
            },
        },
        AccentFile {
            id: "rose",
            label: "Rose",
            dark: SlotsFile {
                base: "#e0507f",
                text: "#e0507f",
                subtle: "#30161e",
                on_accent: "#111111",
                focus_outline: "#e0507f",
                selection_editor: "#e0507f66",
            },
            white: SlotsFile {
                base: "#e0507f",
                text: "#be446c",
                subtle: "#f2e1e9",
                on_accent: "#111111",
                focus_outline: "#be446c",
                selection_editor: "#e0507f33",
            },
        },
        AccentFile {
            id: "crimson",
            label: "Crimson",
            dark: SlotsFile {
                base: "#dc2626",
                text: "#e03c3c",
                subtle: "#2f0e0e",
                on_accent: "#ffffff",
                focus_outline: "#e03c3c",
                selection_editor: "#dc262666",
            },
            white: SlotsFile {
                base: "#dc2626",
                text: "#d12424",
                subtle: "#f1dcde",
                on_accent: "#ffffff",
                focus_outline: "#d12424",
                selection_editor: "#dc262633",
            },
        },
        AccentFile {
            id: "slate",
            label: "Slate",
            dark: SlotsFile {
                base: "#f4f5f7",
                text: "#f4f5f7",
                subtle: "#333334",
                on_accent: "#111111",
                focus_outline: "#f4f5f7",
                selection_editor: "#f4f5f766",
            },
            white: SlotsFile {
                base: "#20232b",
                text: "#20232b",
                subtle: "#dbdcdf",
                on_accent: "#ffffff",
                focus_outline: "#20232b",
                selection_editor: "#20232b33",
            },
        },
    ];
    ACCENTS
        .iter()
        .map(|file| AccentPreset {
            id: file.id.to_owned(),
            label: file.label.to_owned(),
            dark: parse_slots(SlotsFile {
                base: file.dark.base,
                text: file.dark.text,
                subtle: file.dark.subtle,
                on_accent: file.dark.on_accent,
                focus_outline: file.dark.focus_outline,
                selection_editor: file.dark.selection_editor,
            }),
            white: parse_slots(SlotsFile {
                base: file.white.base,
                text: file.white.text,
                subtle: file.white.subtle,
                on_accent: file.white.on_accent,
                focus_outline: file.white.focus_outline,
                selection_editor: file.white.selection_editor,
            }),
        })
        .collect()
}
