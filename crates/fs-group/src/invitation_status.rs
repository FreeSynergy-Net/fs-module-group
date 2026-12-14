//! The states of an invitation as objects: the kind of waiting thing that has a deadline.
//!
//! Pattern: State, extending the base `pending::Status` (an invitation state is a `Status` that names the contract's state and says
//! how a stored state reads at a given time). Only the open state looks at the deadline: past it, it reads as expired. Nothing is
//! stored for that and no job runs; the time is passed in. The one `match` over the small closed contract enum stands in [`of`].

use fs_kernel_group_directory::groups::shared::Utc;
use fs_kernel_group_directory::groups::{Error, InvitationState, Result, StorageKind};

use crate::pending::{Status, lapsed};

/// A state of an invitation.
pub trait InvitationStatus: Status {
    /// The contract's word for this state.
    fn state(&self) -> InvitationState;
    /// The state this stored state reads as at `now`, given the invitation's deadline.
    fn seen(&self, _deadline: Option<Utc>, _now: i64) -> InvitationState {
        self.state()
    }
    /// `Ok` when an invitation in this STORED state can be answered at `now`; a closed one says how, an open one past its deadline
    /// says `Expired` (the contract's error for answering too late).
    ///
    /// # Errors
    /// `InvitationClosed(state)`, or `Expired { at }`.
    fn ensure_open_at(&self, _deadline: Option<Utc>, _now: i64) -> Result<()> {
        self.ensure_open()
    }
}

macro_rules! status {
    ($name:ident, $word:literal, $state:expr) => {
        struct $name;
        impl Status for $name {
            fn word(&self) -> &'static str {
                $word
            }
            fn is_open(&self) -> bool {
                false
            }
            fn closed(&self) -> Error {
                Error::InvitationClosed($state)
            }
        }
        impl InvitationStatus for $name {
            fn state(&self) -> InvitationState {
                $state
            }
        }
    };
}

status!(Accepted, "accepted", InvitationState::Accepted);
status!(Declined, "declined", InvitationState::Declined);
status!(Revoked, "revoked", InvitationState::Revoked);
status!(Expired, "expired", InvitationState::Expired);

/// Waiting for the invited person: the only state that can be answered, and the only one that runs out.
struct Open;

impl Status for Open {
    fn word(&self) -> &'static str {
        "pending"
    }
    fn is_open(&self) -> bool {
        true
    }
    fn closed(&self) -> Error {
        Error::InvitationClosed(InvitationState::Pending)
    }
}

impl InvitationStatus for Open {
    fn state(&self) -> InvitationState {
        InvitationState::Pending
    }
    fn seen(&self, deadline: Option<Utc>, now: i64) -> InvitationState {
        if lapsed(deadline.map(|d| d.millis()), now) {
            InvitationState::Expired
        } else {
            InvitationState::Pending
        }
    }
    fn ensure_open_at(&self, deadline: Option<Utc>, now: i64) -> Result<()> {
        match deadline.filter(|d| lapsed(Some(d.millis()), now)) {
            Some(at) => Err(Error::Expired { at }),
            None => Ok(()),
        }
    }
}

/// Every state of an invitation.
pub const ALL: [&dyn InvitationStatus; 5] = [&Open, &Accepted, &Declined, &Revoked, &Expired];

/// The state object of a contract state (the one `match` over the small closed enum).
#[must_use]
pub fn of(state: InvitationState) -> &'static dyn InvitationStatus {
    match state {
        InvitationState::Pending => &Open,
        InvitationState::Accepted => &Accepted,
        InvitationState::Declined => &Declined,
        InvitationState::Revoked => &Revoked,
        InvitationState::Expired => &Expired,
    }
}

/// The state object of a stored word.
///
/// # Errors
/// `Storage(Corrupt)` for a word that is no state.
pub fn of_word(word: &str) -> Result<&'static dyn InvitationStatus> {
    ALL.iter()
        .find(|s| s.word() == word)
        .copied()
        .ok_or(Error::Storage(StorageKind::Corrupt))
}

/// The state object an invitation reads as at `now`: its stored state, except that an open one past its deadline is expired.
#[must_use]
pub fn at(
    stored: InvitationState,
    deadline: Option<Utc>,
    now: i64,
) -> &'static dyn InvitationStatus {
    of(of(stored).seen(deadline, now))
}
