//! The three modes of an edge as objects behind ONE trait; the stored word and the rule crate's mode are mapped here and nowhere else.
//!
//! Pattern: Strategy (each mode is an object that knows its stored word, the mode of the rule crate and whether it needs the
//! consent of both sides). A fourth kind later is a new object in [`ALL`], not a new arm elsewhere. The one `match` below
//! is over the small closed contract enum and stands in exactly this place.

use fs_kernel_group_directory::groups::NestingMode;
use fs_kernel_group_directory::groups::{Error, Result, StorageKind};
use fs_lib_group_nesting::Mode;

/// What one mode of an edge is and does.
pub trait EdgeMode: Sync {
    /// The contract's word for this mode.
    fn contract(&self) -> NestingMode;
    /// The stored word (the same list as the column `MODES` of the registry).
    fn word(&self) -> &'static str;
    /// The mode in the rule crate.
    fn rule(&self) -> Mode;
    /// Whether making an edge this mode needs the agreement of both sides (a mode that carries members or rights does,
    /// the display-only one does not: "leaving and weakening always work for one side").
    fn needs_both_sides(&self) -> bool;
}

struct BottomUp;
struct TopDown;
struct Single;

impl EdgeMode for BottomUp {
    fn contract(&self) -> NestingMode {
        NestingMode::BottomUp
    }
    fn word(&self) -> &'static str {
        "bottom_up"
    }
    fn rule(&self) -> Mode {
        Mode::BottomUp
    }
    fn needs_both_sides(&self) -> bool {
        true
    }
}
impl EdgeMode for TopDown {
    fn contract(&self) -> NestingMode {
        NestingMode::TopDown
    }
    fn word(&self) -> &'static str {
        "top_down"
    }
    fn rule(&self) -> Mode {
        Mode::TopDown
    }
    fn needs_both_sides(&self) -> bool {
        true
    }
}
impl EdgeMode for Single {
    fn contract(&self) -> NestingMode {
        NestingMode::Single
    }
    fn word(&self) -> &'static str {
        "single"
    }
    fn rule(&self) -> Mode {
        Mode::Single
    }
    fn needs_both_sides(&self) -> bool {
        false
    }
}

/// Every mode there is, in the order of the stored words.
pub const ALL: [&dyn EdgeMode; 3] = [&BottomUp, &TopDown, &Single];

/// The mode object of a contract mode.
#[must_use]
pub fn of(mode: NestingMode) -> &'static dyn EdgeMode {
    match mode {
        NestingMode::BottomUp => &BottomUp,
        NestingMode::TopDown => &TopDown,
        NestingMode::Single => &Single,
    }
}

/// The mode object of a stored word.
///
/// # Errors
/// `Storage(Corrupt)` for a word that is no mode (never guessed).
pub fn of_word(word: &str) -> Result<&'static dyn EdgeMode> {
    ALL.iter()
        .find(|m| m.word() == word)
        .copied()
        .ok_or(Error::Storage(StorageKind::Corrupt))
}
