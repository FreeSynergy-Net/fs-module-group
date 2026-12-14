//! Who asks, when, and under which depth limit: the one object every nesting call carries.
//!
//! Pattern: Parameter Object (who asks, when, under which limit; the rights live here, once; which groups the asker may not know of is
//! the object `Visibility` the asker carries). Only an asker the facts port names as a human holds `Manage` here; for anyone else (an AI,
//! unknown, a port that fails: fail closed, nobody is labelled) a sensitive group and an admin group answer `NotFound` first (no `Forbidden`:
//! that would tell that it exists); the depth limit is the profile value the provider was given, never a constant.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Utc};
use fs_kernel_group_directory::groups::{Error, PersonFacts, Result, Right, RoleBook, RoleRef};
use fs_lib_group_nesting::DepthLimit;

use crate::ai_rule::{Agent, may_hold};
use crate::codec::no_group;
use crate::nest_load::Loaded;
use crate::roles::{self, Grant};
use crate::standing;
use crate::tx::Tx;
use crate::visibility::Visibility;

/// What a call runs under: the time, the depth limit and how long an invitation lives (profile data the provider was given).
///
/// Pattern: Parameter Object (keeps `Asker::new` short).
#[derive(Clone, Copy)]
pub(crate) struct Terms {
    pub(crate) now: i64,
    pub(crate) limit: DepthLimit,
    /// How long an invitation lives when its sender names no end (`None` = it does not run out).
    pub(crate) invitation_lifetime: Option<Duration>,
}

/// The asking person for one call.
pub(crate) struct Asker<'a> {
    actor: &'a PersonRef,
    /// Whether the facts port names the asker as a human. Anything else (an AI, unknown, a port that fails) is "may not".
    human: bool,
    now: i64,
    limit: DepthLimit,
    /// How long an invitation lives when its sender names no end (profile data; `None` = it does not run out).
    invitation_lifetime: Option<Duration>,
    /// The groups this asker may not know of.
    seen: Visibility,
    /// The role book (which role exists, which one is an admin role).
    book: Arc<dyn RoleBook>,
    /// The facts port: asked again for a person who is NOT the asker (the sender of an invitation or a request, at answer time).
    facts: Arc<dyn PersonFacts>,
}

/// What the facts port says of `who`: only `Some(false)` is a human (an AI, unknown, a port that fails: `Some(true)` or `None`).
pub(crate) async fn agent_of(facts: &dyn PersonFacts, who: &PersonRef) -> Agent {
    facts.is_agent(who).await.ok().flatten()
}

/// Whether the facts port names `who` a human.
pub(crate) async fn named_human(facts: &dyn PersonFacts, who: &PersonRef) -> bool {
    agent_of(facts, who).await == Some(false)
}

impl<'a> Asker<'a> {
    /// The ONE way to make an asker, for the door of the provider (`LocalGroups::asker`, which asks the facts port): nobody
    /// outside the crate can build one, so nobody can claim to be a human or choose the actor.
    pub(crate) fn new(
        actor: &'a PersonRef,
        human: bool,
        terms: Terms,
        seen: Visibility,
        book: Arc<dyn RoleBook>,
        facts: Arc<dyn PersonFacts>,
    ) -> Self {
        Self {
            actor,
            human,
            now: terms.now,
            limit: terms.limit,
            invitation_lifetime: terms.invitation_lifetime,
            seen,
            book,
            facts,
        }
    }

    /// The asking person.
    #[must_use]
    pub fn actor(&self) -> &'a PersonRef {
        self.actor
    }

    /// The time of this call.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.now
    }

    /// The end of an invitation: the one its sender named, else now plus the profile's lifetime, else none.
    #[must_use]
    pub fn deadline(&self, named: Option<Utc>) -> Option<Utc> {
        named.or_else(|| {
            let ms = i64::try_from(self.invitation_lifetime?.as_millis()).unwrap_or(i64::MAX);
            Some(Utc::from_millis(self.now.saturating_add(ms)))
        })
    }

    /// The depth limit of this call (the value of the profile).
    #[must_use]
    pub fn limit(&self) -> DepthLimit {
        self.limit
    }
}

impl Asker<'_> {
    /// Whether this asker may not know of the group at all (sensitive or admin group, for an asker who is not a human).
    #[must_use]
    pub fn hides(&self, group: ObjectId) -> bool {
        self.seen.hides(group)
    }

    /// `NotFound` for a group hidden from this asker, asked FIRST by every path that takes a group id, before any other error.
    ///
    /// # Errors
    /// `NotFound`.
    pub fn not_hidden(&self, group: ObjectId) -> Result<()> {
        self.seen.check(group)
    }

    /// What giving `role` needs (the words of the stage, else any role of the book).
    ///
    /// # Errors
    /// `Invalid(Role)`, `Unavailable(People)`.
    pub async fn grantable(&self, role: Option<&RoleRef>) -> Result<Grant> {
        roles::grantable_in(self.book.as_ref(), role).await
    }

    /// `Ok` for a living group the asker may know of; else the contract's `NotFound`.
    ///
    /// # Errors
    /// `NotFound` for an unknown, trashed or (for an AI) sensitive group.
    pub fn visible(&self, l: &Loaded, id: ObjectId) -> Result<()> {
        match l.facts.get(&id) {
            Some(f) if f.living && !self.hides(id) => Ok(()),
            _ => Err(no_group(id)),
        }
    }

    /// Whether the asker holds `Manage` of `group` (an AI never does).
    ///
    /// # Errors
    /// `Storage`.
    pub async fn manages(&self, c: &Tx<'_>, group: ObjectId) -> Result<bool> {
        if !may_hold(self.standing(), false, Right::Manage) {
            return Ok(false);
        }
        Ok(crate::holding::decide(c, group, self.actor, Right::Manage)
            .await?
            .allowed)
    }

    /// `Ok` when the asker may write with `right` at `group`: only a human does (an AI never adds, invites or removes), and she must hold it.
    ///
    /// # Errors
    /// `Forbidden { group, right }`.
    pub async fn need_write(&self, c: &Tx<'_>, group: ObjectId, right: Right) -> Result<()> {
        self.need_human(group, right)?;
        standing::need(c, group, self.actor, right).await
    }

    /// `Ok` only for an asker the facts port names a human; else `Forbidden { group, right }`. The human half of `need_write`, alone
    /// for a write that has no group yet to hold a right at (`create`: `group` is the id the new group would get).
    ///
    /// # Errors
    /// `Forbidden { group, right }`.
    pub fn need_human(&self, group: ObjectId, right: Right) -> Result<()> {
        if may_hold(self.standing(), false, right) {
            Ok(())
        } else {
            Err(Error::Forbidden { group, right })
        }
    }

    /// Whether `who` (NOT the asker: the sender of a waiting invitation or request) STILL may hold `right` (the one rule of
    /// `ai_rule`, as at grant time) and STILL holds it at `group`, now, at answer time. `false` also for an AI, an unknown status or
    /// a failing port (fail closed). Read inside the transaction of the answer, so nothing can change between this and the write.
    ///
    /// # Errors
    /// `Storage`.
    pub async fn sender_still(
        &self,
        c: &Tx<'_>,
        who: &PersonRef,
        group: ObjectId,
        right: Right,
    ) -> Result<bool> {
        if !may_hold(agent_of(self.facts.as_ref(), who).await, false, right) {
            return Ok(false);
        }
        Ok(crate::holding::decide(c, group, who, right).await?.allowed)
    }

    /// What the facts port says of `who` (the holder of a grant, a member of a group).
    pub async fn agent_of(&self, who: &PersonRef) -> Agent {
        agent_of(self.facts.as_ref(), who).await
    }

    /// The standing of the asker herself, from the call's start: a human, else not known (anything but a human is "may not").
    fn standing(&self) -> Agent {
        self.human.then_some(false)
    }

    /// Whether the asker is named a human by the facts port (anything else may not hold `Manage`).
    #[must_use]
    pub fn is_human(&self) -> bool {
        self.human
    }

    /// The row of a living group the asker may know of (an unknown, trashed or, for an AI, sensitive group is `NotFound`).
    ///
    /// # Errors
    /// `NotFound`, `Storage`.
    pub async fn open(&self, c: &Tx<'_>, group: ObjectId) -> Result<crate::rows::Row> {
        match crate::rows::load(c, group).await? {
            Some(r) if r.deleted.is_none() && !self.hides(group) => Ok(r),
            _ => Err(no_group(group)),
        }
    }

    /// Whether the asker may read the log, the grants and the member list of an existing group: its visibility lets her, or she
    /// holds a right (`Read` is covered by every right). A group an AI may not know is not readable.
    ///
    /// # Errors
    /// `Storage`.
    pub async fn can_read(&self, c: &Tx<'_>, group: &crate::rows::Row) -> Result<bool> {
        let g = &group.group;
        if self.hides(g.id) {
            return Ok(false);
        }
        if standing::may_see(c, g.id, g.visibility, g.sensitive, self.actor).await? {
            return Ok(true);
        }
        Ok(crate::holding::decide(c, g.id, self.actor, Right::Read)
            .await?
            .allowed)
    }

    /// `Ok` when the asker holds `Manage` of `group`; else `Forbidden`.
    ///
    /// # Errors
    /// `Forbidden { group, right: Manage }`.
    pub async fn need_manage(&self, c: &Tx<'_>, group: ObjectId) -> Result<()> {
        if self.manages(c, group).await? {
            Ok(())
        } else {
            Err(Error::Forbidden {
                group,
                right: Right::Manage,
            })
        }
    }

    /// Whether the asker may read `group` in paths and answers: not hidden, and a sensitive group only with a view of its members.
    ///
    /// # Errors
    /// `Storage`.
    pub async fn readable(&self, c: &Tx<'_>, l: &Loaded, group: ObjectId) -> Result<bool> {
        let Some(f) = l.facts.get(&group).filter(|f| f.living) else {
            return Ok(false);
        };
        if self.hides(group) {
            return Ok(false);
        }
        if !f.sensitive {
            return Ok(true);
        }
        standing::may_see(c, group, f.visibility, f.sensitive, self.actor).await
    }

    /// The groups of `ids` the asker may read.
    ///
    /// # Errors
    /// `Storage`.
    pub async fn readable_set(
        &self,
        c: &Tx<'_>,
        l: &Loaded,
        ids: impl IntoIterator<Item = ObjectId>,
    ) -> Result<BTreeMap<ObjectId, bool>> {
        let mut out = BTreeMap::new();
        for id in ids {
            if let std::collections::btree_map::Entry::Vacant(v) = out.entry(id) {
                v.insert(self.readable(c, l, id).await?);
            }
        }
        Ok(out)
    }
}
