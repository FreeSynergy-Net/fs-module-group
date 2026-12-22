//! `GroupRights`: the ONE rights rule of the group kinds (`sees`, `decide`, `hidden`), answered from the in-memory `GroupIndex`.
//!
//! Pattern: Specification (one object answers "does this asker see this group, and may they do this to it") over the Snapshot of
//! `GroupIndex`. Deviation: none; the index is the Observer's product, kept by the one writer (see `index.rs`).
//!
//! Who asks is read from the door-stamped initiator of the `Context` (`in_person`, `actor`), never from `claimed()` and never
//! from the facts port (joint advisor answer, Q2): a person at their own connection is a human; a bot is an AI; a run or a module seat is
//! unknown, and unknown is treated as "not a human" (fail closed). A cold or broken index answers `NotYet` to every `decide` and
//! hides every record (`sees`), the same for everyone, which tells nothing per record. The time of the question (`ask.at`) is not used:
//! the snapshot is the state "now"; an imported event of the past is the importer's question, not this rule's.

use std::sync::{Arc, RwLock};

use fs_kernel_group_directory::groups::Right;
use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::id_of_reference;
use fs_kernel_interfaces::decision::{Decide, Needed, Pending, Ruling};
use fs_kernel_interfaces::module::{
    Actor, Allowed, Ask, Context, Denied, HiddenReason, RightsRules, Seen, Verdict,
};
use fs_kernel_types::{BasicValue as _, Reference};

use crate::ai_rule::Agent;
use crate::index::{Answer, GroupIndex};
use crate::nest_load::WhoKey;

/// The group no one may see or may not change: the same word as a record that is not there (no oracle).
const UNKNOWN_RECORD: Denied = Denied::fixed("unknown-record");
/// The asker sees the group but holds no right for this word.
const NO_RIGHT: Denied = Denied::fixed("no-group-right");

/// What a command word of the group sheet needs: nothing at the group, or one right AT the group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    /// Reads and personal words: the asker only has to see the group (rights of reading decide the rest in the provider).
    Sight,
    /// A right at the group the record names.
    Right(Right),
}

/// The words of the group sheet and what each needs. One table, one place; a word not in it is refused (fail closed).
const WORDS: &[(&str, Need)] = &[
    ("group.get", Need::Sight),
    ("group.list", Need::Sight),
    ("group.search", Need::Sight),
    ("group.member.list", Need::Sight),
    ("group.ancestors", Need::Sight),
    ("group.descendants", Need::Sight),
    ("member.effective", Need::Sight),
    ("nesting.list", Need::Sight),
    ("nesting.requests", Need::Sight),
    ("invitation.list", Need::Sight),
    ("invitation.mine", Need::Sight),
    ("invitation.answer", Need::Sight),
    ("group.update", Need::Right(Right::Manage)),
    ("group.delete", Need::Right(Right::Manage)),
    ("group.restore", Need::Right(Right::Manage)),
    ("group.member.role", Need::Right(Right::Manage)),
    ("group.member.add", Need::Right(Right::AddMembers)),
    ("group.member.remove", Need::Right(Right::RemoveMembers)),
    ("invitation.send", Need::Right(Right::AddMembers)),
    ("invitation.revoke", Need::Right(Right::RemoveMembers)),
    ("nesting.request", Need::Right(Right::Manage)),
    ("nesting.effect", Need::Right(Right::Manage)),
    ("nesting.answer", Need::Right(Right::Manage)),
    ("nesting.withdraw", Need::Right(Right::Manage)),
    ("nesting.mode", Need::Right(Right::Manage)),
    ("nesting.remove", Need::Right(Right::Manage)),
];

/// The command that makes a new group: free for a human, never for anything else.
const CREATE: &str = "group.create";

/// The index the one writer keeps current and the rules read.
pub type SharedIndex = Arc<RwLock<GroupIndex>>;

/// The rights rule of the group kinds.
#[derive(Clone)]
pub struct GroupRights {
    index: SharedIndex,
}

impl GroupRights {
    /// The rule over `index`.
    #[must_use]
    pub fn new(index: SharedIndex) -> Self {
        Self { index }
    }

    fn standing(who: &Context) -> (bool, Agent) {
        let human = who.in_person();
        let agent = if human {
            Some(false)
        } else if who.actor() == Actor::Bot {
            Some(true)
        } else {
            None
        };
        (human, agent)
    }

    /// The group a record names, if it names one.
    fn group_of(record: &str) -> Option<ObjectId> {
        Reference::parse(record)
            .ok()
            .and_then(|r| id_of_reference(&r))
    }

    /// The index, or `None` when a writer died inside the lock: nothing is trusted then, every answer is cold.
    fn read(&self) -> Option<std::sync::RwLockReadGuard<'_, GroupIndex>> {
        self.index.read().ok()
    }

    fn hidden(&self, human: bool, group: ObjectId) -> Answer<bool> {
        self.read()
            .map_or(Answer::Unavailable, |i| i.hidden(human, group))
    }
}

fn cold() -> Verdict {
    Ruling::NotYet(Pending::missing(Needed::unreadable()))
}

impl Decide<Ask<'_>> for GroupRights {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'_>) -> Verdict {
        let (human, agent) = Self::standing(ask.who);
        if ask.command == CREATE {
            return if human {
                Ruling::Yes(Allowed::new())
            } else {
                Ruling::No(NO_RIGHT)
            };
        }
        let Some(&(_, need)) = WORDS.iter().find(|(w, _)| *w == ask.command) else {
            return Ruling::No(NO_RIGHT);
        };
        let Some(record) = ask.record else {
            // A Sight word without a record (a list, a search, my invitations) goes on: `sees` cuts the records it returns.
            // A word that needs a right AT a group never passes without the record that names the group.
            if matches!(need, Need::Right(_)) {
                return Ruling::No(NO_RIGHT);
            }
            return if self.read().is_some_and(|i| i.is_ready()) {
                Ruling::Yes(Allowed::new())
            } else {
                cold()
            };
        };
        let Some(group) = Self::group_of(record) else {
            return Ruling::No(UNKNOWN_RECORD);
        };
        // ONE read guard for the whole question: a snapshot swap cannot mix two states.
        let Some(index) = self.read() else {
            return cold();
        };
        match index.hidden(human, group) {
            Answer::Unavailable => return cold(),
            Answer::Ready(true) => return Ruling::No(UNKNOWN_RECORD),
            Answer::Ready(false) => {}
        }
        let Need::Right(right) = need else {
            return Ruling::Yes(Allowed::new());
        };
        match index.holds(&WhoKey::of(ask.who.person()), agent, group, right) {
            Answer::Unavailable => cold(),
            Answer::Ready(true) => Ruling::Yes(Allowed::new()),
            Answer::Ready(false) => Ruling::No(NO_RIGHT),
        }
    }
}

impl RightsRules for GroupRights {
    fn hidden(&self, _who: &Context, _record: &str, _field: &str) -> Option<HiddenReason> {
        // A group has no secret field: `sensitive` is a plain field a human sees (the record itself is hidden by `sees`).
        None
    }

    fn sees(&self, who: &Context, record: &str) -> Seen {
        let (human, _) = Self::standing(who);
        let Some(group) = Self::group_of(record) else {
            // Not a group id (a member or invitation record). The index cannot yet resolve the group of such a record, so
            // only a human (who sees every known group) sees it; anyone else gets Hidden until that path exists.
            let ready = self.read().is_some_and(|i| i.is_ready());
            return if human && ready {
                Seen::Visible
            } else {
                Seen::Hidden
            };
        };
        match self.hidden(human, group) {
            Answer::Ready(false) => Seen::Visible,
            Answer::Ready(true) | Answer::Unavailable => Seen::Hidden,
        }
    }
}
