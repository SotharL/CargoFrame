//! The layout of a CargoFrame window: blocks on a 12-column grid, and the checks the builder
//! shows as status chips.
//!
//! Each trigger owns one layout. A new layout is empty. The model has no file or UI code; the
//! config crate adds JSON on top and the Svelte builder edits the same shape.

pub mod capabilities;
pub mod grid;
pub mod model;
pub mod reach;
pub mod templates;
pub mod validate;

pub use capabilities::{Capabilities, Capability, CustomShape, Support};
pub use model::*;
pub use reach::{effective_mappings, reach, select, BlockReach, Reach, Role, Selection, Verdict};
pub use validate::{
    sharing_mode, sharing_state, validate, worst, Code, ConnectionInfo, ConnectionKind,
    ConnectionState, FieldNeed, Issue, ListInfo, PathStep, Registry, Severity, SharingMode,
    SharingState, TOO_MANY_BUTTONS,
};

/// Version written into every layout file so later releases can migrate old ones. 2 (0.9.4): its
/// values are written the short way (`{gpu}`, not `{{rule.gpu}}`; #178).
pub const SCHEMA_VERSION: u32 = 2;

/// Sharing buttons a window shows. Each block carries one box per button, and five fit.
pub const MAX_SHARING_BUTTONS: usize = 5;

/// Columns in the grid of a layout that does not say (it can have more, to be wider).
pub const GRID_COLUMNS: u32 = 12;
/// The fewest and the most columns a layout can have.
pub const MIN_COLUMNS: u32 = 12;
pub const MAX_COLUMNS: u32 = 24;
