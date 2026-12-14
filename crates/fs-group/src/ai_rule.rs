//! The one rule of who may HOLD a right: asked when a grant is given and again whenever a right is used.
//!
//! Pattern: Specification (one pure question, "may a person of this standing hold this right here", answered in ONE place; the grant
//! path turns a refusal into the contract's typed error, the use paths into `Forbidden`). Only a person the facts port names a human
//! holds a right that changes who is in a group or who manages it (`AddMembers`, `RemoveMembers`, `Manage`); an AI or a person of unknown
//! status (fail closed, nobody is labelled) holds none of them, and no right at all at a sensitive group. Reading a plain group stays open.

use fs_kernel_group_directory::groups::{Error, Result, Right};

/// What the facts port said of a person: `Some(false)` a human, `Some(true)` an AI, `None` not known (also a failing port).
pub type Agent = Option<bool>;

/// Whether a person of this standing may hold `right` at a group that is (or is not) `sensitive`. In doubt no.
#[must_use]
pub fn may_hold(agent: Agent, sensitive: bool, right: Right) -> bool {
    agent == Some(false) || !(sensitive || right != Right::Read)
}

/// The same question at grant time, as the contract's typed refusal: `AgentNotAdmin` for an AI, `AiStatusUnknown` for the rest.
///
/// # Errors
/// `AgentNotAdmin`, `AiStatusUnknown`.
pub fn ensure_may_hold(agent: Agent, sensitive: bool, right: Right) -> Result<()> {
    if may_hold(agent, sensitive, right) {
        return Ok(());
    }
    Err(if agent == Some(true) {
        Error::AgentNotAdmin
    } else {
        Error::AiStatusUnknown
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITES: [Right; 3] = [Right::AddMembers, Right::RemoveMembers, Right::Manage];

    #[test]
    fn a_human_holds_everything() {
        for right in WRITES.into_iter().chain([Right::Read]) {
            assert!(may_hold(Some(false), true, right));
            assert!(may_hold(Some(false), false, right));
        }
    }

    #[test]
    fn an_ai_or_unknown_holds_no_write_right_and_nothing_at_a_sensitive_group() {
        for agent in [Some(true), None] {
            for right in WRITES {
                assert!(!may_hold(agent, false, right), "{agent:?} {right:?}");
            }
            assert!(!may_hold(agent, true, Right::Read));
            assert!(may_hold(agent, false, Right::Read));
        }
        assert!(matches!(
            ensure_may_hold(Some(true), false, Right::Manage),
            Err(Error::AgentNotAdmin)
        ));
        assert!(matches!(
            ensure_may_hold(None, false, Right::AddMembers),
            Err(Error::AiStatusUnknown)
        ));
    }
}
