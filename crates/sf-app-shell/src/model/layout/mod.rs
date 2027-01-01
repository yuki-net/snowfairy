//! ZoneとPanelの配置を所有する。TabはView参照でありResourceを所有しない。

#![allow(clippy::result_unit_err)]

mod drop;
mod model;
mod mutation;
mod mutation_empty_panel;
mod persist;
mod query;
mod refs;
mod resize;
#[cfg(test)]
mod tests_drops;
#[cfg(test)]
mod tests_refs;
#[cfg(test)]
mod tests_tabs;
#[cfg(test)]
mod tests_zones;

pub use model::{DockLayout, PanelDrop};
pub use refs::{serialize_tab, tab_refers_to, zone_position, zone_position_name};

use sf_ui_kit::time::Instant;
use std::collections::{BTreeMap, HashSet};

use crate::model::panel_layout::{Axis, PanelEdge};
use crate::model::zone::Zone;
use crate::{PanelHost, PanelId, PanelTab};
use sf_protocol::extension_ui::ZonePosition;

const POSITIONS: [ZonePosition; 4] = [
    ZonePosition::Left,
    ZonePosition::Main,
    ZonePosition::Right,
    ZonePosition::Bottom,
];
