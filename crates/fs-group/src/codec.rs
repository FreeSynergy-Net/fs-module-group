//! Between the contract's types and the stored values: the error of the layer as the contract's, ids, times, words, rows.
//!
//! Pattern: Adapter (typed values and errors across the border; a value that cannot be read back is never guessed).

use fs_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef, Utc};
use fs_group_directory::groups::{Error, Missing, NestingMode, Result, StorageKind, Visibility};
use fs_objects::v5;
use turso::Value;

// What does not touch a contract type is the layer's own code (one place): rows and engine values.
pub use v5::codec::{Row, boolean, id_value, int, opt_int, opt_text, text};

/// The error of the layer as the contract's. A problem the contract has no typed word for is `Storage`, never a text.
#[must_use]
#[allow(clippy::needless_pass_by_value)] // used as `map_err(adapt)`, which hands the error over by value
pub fn adapt(e: v5::Error) -> Error {
    match e {
        v5::Error::NotFound(id) => Error::NotFound(Missing::Group(id)),
        v5::Error::Changed { current } => Error::Changed { current },
        // `Invalid` of the layer is a column that does not fit: the module wrote it, so the row or the code is damaged.
        v5::Error::Invalid(_) | v5::Error::Schema(_) => Error::Storage(StorageKind::Corrupt),
        _ => Error::Storage(StorageKind::Other),
    }
}

/// An integer column of a row.
pub fn get_int(row: &Row, i: usize) -> Result<i64> {
    v5::codec::get_int(row, i).map_err(adapt)
}
/// A text column of a row.
pub fn get_text(row: &Row, i: usize) -> Result<String> {
    v5::codec::get_text(row, i).map_err(adapt)
}
/// A text column that may be null.
pub fn get_opt_text(row: &Row, i: usize) -> Result<Option<String>> {
    v5::codec::get_opt_text(row, i).map_err(adapt)
}
/// An integer column that may be null.
pub fn get_opt_int(row: &Row, i: usize) -> Result<Option<i64>> {
    v5::codec::get_opt_int(row, i).map_err(adapt)
}
/// A boolean column.
pub fn get_bool(row: &Row, i: usize) -> Result<bool> {
    v5::codec::get_bool(row, i).map_err(adapt)
}
/// An object-id column.
pub fn get_id(row: &Row, i: usize) -> Result<ObjectId> {
    v5::codec::get_id(row, i).map_err(adapt)
}
/// A time column (UTC milliseconds).
pub fn get_utc(row: &Row, i: usize) -> Result<Utc> {
    get_int(row, i).map(Utc::from_millis)
}
/// The three columns of a person (id, art, abzug). A kind of person without a stored word is refused, never written as another.
pub fn person_values(p: &PersonRef) -> Result<[Value; 3]> {
    v5::codec::person_values(p).map_err(adapt)
}
/// The person stored from column `at` on.
pub fn person_of(row: &Row, at: usize) -> Result<PersonRef> {
    v5::codec::person_of(row, at).map_err(adapt)
}
/// The stored word of a person kind; a kind without one is refused.
pub fn art_word(a: PersonArt) -> Result<&'static str> {
    v5::codec::art_word(a).map_err(adapt)
}

/// The stored words of `Visibility` (the same list as the column).
const VIS: [(Visibility, &str); 3] = [
    (Visibility::Everyone, "everyone"),
    (Visibility::Members, "members"),
    (Visibility::Managers, "managers"),
];
/// The stored words of `NestingMode` (the same list as the column).
const MODE: [(NestingMode, &str); 3] = [
    (NestingMode::BottomUp, "bottom_up"),
    (NestingMode::TopDown, "top_down"),
    (NestingMode::Single, "single"),
];

/// The stored word of a visibility.
#[must_use]
pub fn visibility_word(v: Visibility) -> &'static str {
    VIS.iter()
        .find(|(x, _)| *x == v)
        .map_or("everyone", |(_, w)| w)
}
/// The visibility of a stored word.
pub fn visibility_of(word: &str) -> Result<Visibility> {
    VIS.iter()
        .find(|(_, w)| *w == word)
        .map(|(x, _)| *x)
        .ok_or(Error::Storage(StorageKind::Corrupt))
}
/// The stored word of a nesting mode.
#[must_use]
pub fn mode_word(m: NestingMode) -> &'static str {
    MODE.iter()
        .find(|(x, _)| *x == m)
        .map_or("bottom_up", |(_, w)| w)
}
/// The nesting mode of a stored word.
pub fn mode_of(word: &str) -> Result<NestingMode> {
    MODE.iter()
        .find(|(_, w)| *w == word)
        .map(|(x, _)| *x)
        .ok_or(Error::Storage(StorageKind::Corrupt))
}

/// `NotFound` of a group (the contract's word for "no such group").
#[must_use]
pub fn no_group(id: ObjectId) -> Error {
    Error::NotFound(Missing::Group(id))
}
