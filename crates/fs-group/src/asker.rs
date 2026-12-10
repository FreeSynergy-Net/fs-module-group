//! Who asks, when, and under which depth limit: the one object every nesting call carries.
//!
//! Pattern: Parameter Object + Specification (the rights and the "an asking AI sees no sensitive group" rule live here, once).
//! An asking AI never holds `Manage` and answers `NotFound` first for a sensitive group (no `Forbidden`: that would tell that
//! it exists). Without a facts port nobody is known as an AI (a card of the module); the depth limit is the profile value the
//! provider was given, never a constant.

use std::collections::BTreeMap;

use fs_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_group_directory::groups::{Error, Result, Right};
use fs_lib_group_nesting::DepthLimit;

use crate::codec::no_group;
use crate::nest_load::{Facts, Loaded};
use crate::standing;
use crate::tx::Tx;

/// The asking person for one call.
pub struct Asker<'a> {
    pub actor: &'a PersonRef,
    pub agent: bool,
    pub now: i64,
    pub limit: DepthLimit,
}

impl Asker<'_> {
    /// Whether this asker may not see a group with these facts at all.
    #[must_use]
    pub fn hides(&self, f: &Facts) -> bool {
        self.agent && f.sensitive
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
        if self.agent {
            return Ok(false);
        }
        Ok(standing::level(c, group, self.actor).await?
            >= fs_group_directory::groups::Level::Manager)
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
