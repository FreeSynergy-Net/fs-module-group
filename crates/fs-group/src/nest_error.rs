//! The "no" of the rule crate as the contract's error, in one place.
//!
//! Pattern: Adapter (a closed enum of the rule crate to a closed enum of the contract; nothing is guessed). The cycle path, the
//! depth and the sensitive arc keep their ids; a pair that is already linked is answered before the rule crate is asked (the
//! contract names the id of the existing edge), so those two words here only guard against a race.

use fs_kernel_group_directory::groups::{ConflictKind, Error, StorageKind};
use fs_lib_group_nesting::{Conflict, NestingError};

use fs_kernel_group_directory::groups::shared::ObjectId;

use crate::codec::no_group;

/// The contract's error for a refused change.
#[must_use]
pub fn contract(e: NestingError<ObjectId>) -> Error {
    match e {
        NestingError::UnknownGroup(g) => no_group(g),
        NestingError::Cycle { path } => Error::Cycle { path },
        NestingError::TooDeep { max } => Error::TooDeep { max: max.get() },
        NestingError::ModeConflict(Conflict::SensitiveFlow { from, to }) => {
            Error::ModeConflict(ConflictKind::SensitiveFlow { from, to })
        }
        NestingError::AiNotMember { group } => Error::AiNotMember { group },
        NestingError::DuplicateGroup(_)
        | NestingError::AlreadyThere { .. }
        | NestingError::NotLinked { .. }
        | NestingError::Undecided => Error::Storage(StorageKind::Other),
    }
}
