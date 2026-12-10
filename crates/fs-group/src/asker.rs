//! Who asks, when, and under which depth limit: the one object every nesting call carries.
//!
//! Pattern: Parameter Object + Specification (the rights and the "an asking AI sees no sensitive group" rule live here, once).
//! Only an asker the facts port names as a human holds `Manage` here and sees a sensitive group; for anyone else (an AI, unknown,
//! a port that fails: fail closed, nobody is labelled) a sensitive group answers `NotFound` first (no `Forbidden`: that would tell that
//! it exists); the depth limit is the profile value the
//! provider was given, never a constant.

use std::collections::BTreeMap;
use std::time::Duration;

use fs_group_directory::groups::shared::{ObjectId, PersonRef, Utc};
use fs_group_directory::groups::{Error, Result, Right};
use fs_lib_group_nesting::DepthLimit;

use crate::codec::no_group;
use crate::nest_load::{Facts, Loaded};
use crate::standing;
use crate::tx::Tx;

/// The asking person for one call.
pub(crate) struct Asker<'a> {
    actor: &'a PersonRef,
    /// Whether the facts port names the asker as a human. Anything else (an AI, unknown, a port that fails) is "may not".
    human: bool,
    now: i64,
    limit: DepthLimit,
    /// How long an invitation lives when its sender names no end (profile data; `None` = it does not run out).
    invitation_lifetime: Option<Duration>,
}

impl<'a> Asker<'a> {
    /// The ONE way to make an asker, for the door of the provider (`LocalGroups::asker`, which asks the facts port): nobody
    /// outside the crate can build one, so nobody can claim to be a human or choose the actor.
    pub(crate) fn new(
        actor: &'a PersonRef,
        human: bool,
        now: i64,
        limit: DepthLimit,
        invitation_lifetime: Option<Duration>,
    ) -> Self {
        Self {
            actor,
            human,
            now,
            limit,
            invitation_lifetime,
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
    /// Whether this asker may not see a group with these facts at all.
    #[must_use]
    pub fn hides(&self, f: &Facts) -> bool {
        !self.human && f.sensitive
    }

    /// `Ok` for a living group the asker may know of; else the contract's `NotFound`.
    ///
    /// # Errors
    /// `NotFound` for an unknown, trashed or (for an AI) sensitive group.
    pub fn visible(&self, l: &Loaded, id: ObjectId) -> Result<()> {
        match l.facts.get(&id) {
            Some(f) if f.living && !self.hides(f) => Ok(()),
            _ => Err(no_group(id)),
        }
    }

    /// Whether the asker holds `Manage` of `group` (an AI never does).
    ///
    /// # Errors
    /// `Storage`.
    pub async fn manages(&self, c: &Tx<'_>, group: ObjectId) -> Result<bool> {
        if !self.human {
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
        if !self.human {
            return Err(Error::Forbidden { group, right });
        }
        standing::need(c, group, self.actor, right).await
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
            Some(r) if r.deleted.is_none() && (self.human || !r.group.sensitive) => Ok(r),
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
        if !self.human && g.sensitive {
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
        if self.hides(f) {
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
