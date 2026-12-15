use super::*;
use crate::ui::components::{Icon, IconName};
use crate::ui::features::settings_coordinator::Change;
use gpui::{Context, Focusable, Window, div, px};
use sf_protocol::settings::{
    Label, OptionSource, SettingControl, SettingDefinition, SettingKey, SettingOption,
    SettingValue, ValueKind,
};
use sf_ui_kit::components::{Popup, PopupPlacement, PopupScope, SurfaceVariant, surface};
use sf_ui_kit::{theme, tokens};

include!("field_rows.rs");
