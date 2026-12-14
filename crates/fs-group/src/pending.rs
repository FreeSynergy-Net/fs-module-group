//! The base of everything that waits for an answer: the states a waiting thing can be in, as objects.
//!
//! Pattern: State (a state is an object that knows its stored word and whether the thing may still be answered or withdrawn).
//! `Status` is the base; a kind of waiting thing extends it with its own states (the nesting request: [`RequestStatus`], the
//! invitation: `invitation_status`, with "expired" as one of its objects; a possible "waiting for admission" comes as a new object,
//! not a branch). The base also says when a deadline has passed ([`lapsed`]); the time is passed in, no clock or job is in here.
//! The transitions return the contract's errors until the decision standard is released.

use fs_kernel_group_directory::groups::{Error, RequestState, Result, StorageKind};

/// A state of a waiting thing.
pub trait Status: Sync {
    /// The stored word.
    fn word(&self) -> &'static str;
    /// Whether the thing can still be answered or withdrawn.
    fn is_open(&self) -> bool;
    /// The contract's error for answering or withdrawing a thing in this state (each kind says its own).
    fn closed(&self) -> Error;
    /// `Ok` while the thing can still be answered; else [`Status::closed`].
    ///
    /// # Errors
    /// The kind's "closed" error when the thing has been answered, withdrawn or has run out.
    fn ensure_open(&self) -> Result<()> {
        if self.is_open() {
            Ok(())
        } else {
            Err(self.closed())
        }
    }
}

/// Whether a deadline (`None` = never) lies at or before `now` (both in milliseconds).
#[must_use]
pub fn lapsed(deadline: Option<i64>, now: i64) -> bool {
    deadline.is_some_and(|t| t <= now)
}

/// A state of a nesting request: a `Status` that names the contract's state.
pub trait RequestStatus: Status {
    /// The contract's word for this state.
    fn state(&self) -> RequestState;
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
            fn closed(&self) -> Error {
                Error::RequestClosed($state)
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
