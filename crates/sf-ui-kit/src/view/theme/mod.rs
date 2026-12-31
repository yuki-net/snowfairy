mod accents;
mod definition;
mod registry;
pub mod syntax;

// テーマ定義とレジストリ
pub use accents::{AccentPreset, AccentSlots, DEFAULT_ACCENT_ID};
pub use definition::{ThemeAppearance, ThemeColors, ThemeDefinition};
pub use registry::{
    accent_presets, accent_swatches, active_accent, active_appearance, active_colors, active_id,
    available, name, register, set_accent, set_active,
};

pub fn colors(cx: &gpui::App) -> ThemeColors {
    active_colors(cx)
}

pub use registry::init;
pub use registry::replace_source;

#[cfg(test)]
mod tests {
    use gpui::rgb;

    use super::*;
    use sf_protocol::extension_ui::ThemeId;

    #[gpui::test]
    fn registered_theme_can_be_activated_without_changing_token_callers(
        test_cx: &mut gpui::TestAppContext,
    ) {
        test_cx.update(|cx| {
            crate::view::theme::init(
                &sf_protocol::extension_ui::ThemeId::new("snowfairy.dark"),
                None,
                cx,
            );
            let original_id = active_id(cx);
            let original_colors = colors(cx);

            let alternate_id = ThemeId::new("test.tokens.alternate");
            let mut alternate_colors = original_colors.clone();
            alternate_colors.accent_text = rgb(0x123456);

            let _ = register(
                ThemeDefinition::new(alternate_id.clone(), alternate_colors),
                cx,
            );
            assert!(set_active(&alternate_id, cx));
            assert_eq!(colors(cx).accent_text, rgb(0x123456));
            assert!(set_active(&original_id, cx));
            assert_eq!(colors(cx).accent_text, original_colors.accent_text);
        });
    }
}
