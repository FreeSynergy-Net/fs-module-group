//! Between the contract's types and the stored values: the error of the layer as the contract's, the enum words of the tables.
//!
//! Pattern: Adapter (typed values and errors across the border; a value that cannot be read back is never guessed).

use fs_group_directory::groups::{Error, Missing, StorageKind};
use fs_objects::v5;

// What does not touch a contract type is the layer's own code (one place): rows and engine values.
pub use v5::codec::{Row, boolean, int, opt_int, opt_text, text};

/// The error of the layer as the contract's. A problem the contract has no typed word for is `Storage`, never a text.
#[must_use]
pub fn adapt(e: v5::Error) -> Error {
    match e {
        v5::Error::NotFound(id) => Error::NotFound(Missing::Group(id)),
        v5::Error::Changed { current } => Error::Changed { current },
        // `Invalid` of the layer is a column that does not fit: the module wrote it, so the row or the code is damaged.
        v5::Error::Invalid(_) | v5::Error::Schema(_) => Error::Storage(StorageKind::Corrupt),
        _ => Error::Storage(StorageKind::Other),
    }
}
