use super::*;
use crate::view::components::{Icon, IconName};
use crate::view::features::settings_coordinator::Change;
use gpui::{Context, Focusable, Window};
use sf_protocol::settings::{
    Label, OptionSource, SettingControl, SettingDefinition, SettingKey, SettingOption,
    SettingValue, ValueKind,
};
use sf_ui_kit::components::form;
use sf_ui_kit::{theme, tokens};

mod effective_values;
mod field_rows;
