//! `GroupIndex`: what the group rules need to answer without a store read, kept in memory by the ONE writer.
//!
//! Pattern: Specification over a Snapshot (the rule object asks pure questions of a snapshot; the module process, the only writer of
//! the group store, replaces the snapshot in the same critical section as the store write and BEFORE the reply, so a removal is in
//! force when its own reply leaves) + Null Object (`Cold`: no snapshot, every answer is `Unavailable`). The change feed of the store only
//! VERIFIES the revision the snapshot was built at; a newer head means the index is cold again (never stale-but-used). A cold or broken
//! index fails closed for EVERYONE with the same `Unavailable`, which tells nothing per record. Pure code: no clock, no store, no thread.

// Not wired yet: the rule object `GroupRights` (the next step, checklist card "Rights check cost") is its only caller; the rows in
// `index_tests.rs` hold the behaviour until then.
#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_group_directory::groups::Right;
use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_lib_group_nesting::Tree;

use crate::ai_rule::{Agent, may_hold};
use crate::holding::covers;
use crate::nest_load::WhoKey;

/// The answer of the index: the fact, or "not ready" (a cold or broken index; the same word for everyone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer<T> {
    /// The index knows.
    Ready(T),
    /// The index is cold or broken: nobody is answered from it.
    Unavailable,
}

/// A group as the rules see it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GroupFact {
    /// The group is sensitive: hidden from an asker who is not a human.
    pub sensitive: bool,
}

/// A current membership: the person and the role word (`None` = no role).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// The group.
    pub group: ObjectId,
    /// The person.
    pub who: WhoKey,
    /// The stored role word, if any.
    pub role: Option<String>,
}

/// A grant in force: a right at a group held by a person or by a group (`via` = the holder group).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GrantFact {
    /// The group the right is AT.
    pub group: ObjectId,
    /// The right.
    pub right: Right,
    /// The holder when it is a person.
    pub person: Option<WhoKey>,
    /// The holder when it is a group (its effective members hold the right).
    pub holder_group: Option<ObjectId>,
}

/// Everything the rules ask, as of one store revision.
pub struct Snapshot {
    /// The store revision this was built at.
    pub revision: u64,
    /// The groups out of the trash.
    pub groups: BTreeMap<ObjectId, GroupFact>,
    /// The current memberships.
    pub held: Vec<Held>,
    /// The grants in force.
    pub grants: Vec<GrantFact>,
    /// The role words the role book calls admin roles (empty while the person module serves no roles: the admin half stays off).
    pub admin_roles: BTreeSet<String>,
    /// The role words that hold `Manage` (`owner`, `manager`): data of the module, not a literal here.
    pub managing_roles: BTreeSet<String>,
    /// The nesting tree (effective members of holder groups).
    pub tree: Tree<ObjectId, WhoKey>,
}

/// The index: a snapshot or nothing.
#[derive(Default)]
pub struct GroupIndex {
    snapshot: Option<Snapshot>,
}

impl GroupIndex {
    /// A cold index: every answer is `Unavailable`.
    #[must_use]
    pub fn cold() -> Self {
        Self::default()
    }

    /// The index over `snapshot` (the writer calls this in the same critical section as the store write, before the reply).
    #[must_use]
    pub fn built(snapshot: Snapshot) -> Self {
        Self {
            snapshot: Some(snapshot),
        }
    }

    /// Checks the revision the store's head is at: a different one (a writer nobody expected, a failed update, a gap) makes the index cold.
    pub fn verify(&mut self, head: u64) {
        if self.snapshot.as_ref().is_some_and(|s| s.revision != head) {
            self.snapshot = None;
        }
    }

    /// Whether the index answers at all.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.snapshot.is_some()
    }

    /// Whether `group` is hidden from an asker who is (`human`) or is not a human (the door-stamped initiator, never the facts port).
    /// A human sees every group her rights let her see; a non-human sees no sensitive group and no group in which an admin role is held.
    /// A group the index does not know (also one in the trash) is hidden from everyone: it answers like a group that is not there.
    #[must_use]
    pub fn hidden(&self, human: bool, group: ObjectId) -> Answer<bool> {
        let Some(s) = &self.snapshot else {
            return Answer::Unavailable;
        };
        let Some(fact) = s.groups.get(&group) else {
            return Answer::Ready(true);
        };
        if human {
            return Answer::Ready(false);
        }
        let admin = s.held.iter().any(|h| {
            h.group == group && h.role.as_ref().is_some_and(|r| s.admin_roles.contains(r))
        });
        Answer::Ready(fact.sensitive || admin)
    }

    /// Whether `who` holds `right` at `group`: through a managing role, a grant held by her, or a grant held by a group she is an effective
    /// member of. An AI or unknown person (`agent`) holds a write right never, and no right at a sensitive group (the one rule `may_hold`).
    #[must_use]
    pub fn holds(&self, who: &WhoKey, agent: Agent, group: ObjectId, right: Right) -> Answer<bool> {
        let Some(s) = &self.snapshot else {
            return Answer::Unavailable;
        };
        let Some(fact) = s.groups.get(&group) else {
            return Answer::Ready(false);
        };
        if !may_hold(agent, fact.sensitive, right) {
            return Answer::Ready(false);
        }
        let managing = s.held.iter().any(|h| {
            h.group == group
                && h.who == *who
                && h.role
                    .as_ref()
                    .is_some_and(|r| s.managing_roles.contains(r))
        });
        let granted = s
            .grants
            .iter()
            .filter(|g| g.group == group && covers(g.right, right))
            .any(|g| match (&g.person, g.holder_group) {
                (Some(p), _) if p == who => true,
                (_, Some(holder)) => s
                    .tree
                    .effective_members(&holder)
                    .iter()
                    .any(|m| m.person == *who),
                _ => false,
            });
        Answer::Ready(managing || granted)
    }
}
