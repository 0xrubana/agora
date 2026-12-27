//! M06 Listing and frame: buildings, households, businesses; frame freezing.
//!
//! Other modules may only call this crate's public interface, never its tables.

mod field;
mod unit;

pub use field::{
    Block, BlockDetail, BlockStatus, Duplicate, EditUnit, Frame, FrameUnit, SavedUnit, add_unit,
    block_detail, blocks, edit_unit, frame_units, frames, freeze, set_block_status,
    settle_duplicate,
};
pub use unit::{
    Identity, ImportUnits, ImportedUnits, NewUnit, Unit, UnitKind, UnitPage, UnitRef, distance_m,
    get_unit, import_units, list_units, match_unit, normalize, open_units, stage_units,
};
