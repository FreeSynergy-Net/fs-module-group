//! The base of everything that waits for an answer: the states a waiting thing can be in, as objects.
//!
//! Pattern: State (a state is an object that knows its stored word and whether the thing may still be answered or withdrawn).
//! `Status` is the base; a kind of waiting thing extends it with its own states (the nesting request: [`RequestStatus`], an
//! invitation later adds its own objects, including "expired" and a possible "waiting for admission" as a new object, not a branch).
//! The transitions return the contract's errors until the decision standard is released; no clock or job is in here.

use fs_group_directory::groups::{Error, RequestState, Result, StorageKind};

/// A state of a waiting thing.
pub trait Status: Sync {
    /// The stored word.
    fn word(&self) -> &'static str;
    /// Whether the thing can still be answered or withdrawn.
    fn is_open(&self) -> bool;
}

/// A state of a nesting request: a `Status` that names the contract's state.
pub trait RequestStatus: Status {
    /// The contract's word for this state.
    fn state(&self) -> RequestState;
    /// `Ok` while the request can still be answered; else `RequestClosed(state)`.
    ///
    /// # Errors
    /// `RequestClosed` when the request has been answered or withdrawn.
    fn ensure_open(&self) -> Result<()> {
        if self.is_open() {
            Ok(())
        } else {
            Err(Error::RequestClosed(self.state()))
        }
    }
}

macro_rules! status {
    ($name:ident, $word:literal, $state:expr, $open:literal) => {
        struct $name;
        impl Status for $name {
            fn word(&self) -> &'static str {
                $word
            }
            fn is_open(&self) -> bool {
                $open
            }
        }
        impl RequestStatus for $name {
            fn state(&self) -> RequestState {
                $state
            }
        }
    };
}

status!(Open, "pending", RequestState::Pending, true);
status!(Approved, "approved", RequestState::Approved, false);
status!(Declined, "declined", RequestState::Declined, false);
status!(Withdrawn, "withdrawn", RequestState::Withdrawn, false);

/// Every state of a nesting request.
pub const ALL: [&dyn RequestStatus; 4] = [&Open, &Approved, &Declined, &Withdrawn];

/// The state object of a contract state (the one `match` over the small closed enum).
#[must_use]
pub fn of(state: RequestState) -> &'static dyn RequestStatus {
    match state {
        RequestState::Pending => &Open,
        RequestState::Approved => &Approved,
        RequestState::Declined => &Declined,
        RequestState::Withdrawn => &Withdrawn,
    }
}

/// The state object of a stored word.
///
/// # Errors
/// `Storage(Corrupt)` for a word that is no state.
pub fn of_word(word: &str) -> Result<&'static dyn RequestStatus> {
    ALL.iter()
        .find(|s| s.word() == word)
        .copied()
        .ok_or(Error::Storage(StorageKind::Corrupt))
}
