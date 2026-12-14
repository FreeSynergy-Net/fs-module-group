//! Which groups an asker may not know of at all: the ONE object behind every "answer `NotFound` first".
//!
//! Pattern: Specification (one question, "is this group hidden from this asker", answered in one place; the records, members, rights,
//! log, nesting and invitation paths all ask it before any other error, so a hidden group answers like a group that does not exist).
//! A human sees every group her rights let her see (that is the work of `standing`, not of this object). An asker who is not a human
//! (an AI, an unknown account, a facts port that fails: nobody is labelled a human on a doubt) does not see a sensitive group and
//! does not see an admin group, that is a group in which an admin role of the role book is held. There is no `Forbidden` here: it
//! would tell that the group exists.

use std::collections::BTreeSet;

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{Result, RoleBook};

use crate::codec::{get_bool, get_id, get_opt_text, no_group};
use crate::roles;
use crate::store::Store;

/// The groups one asker may not know of (empty for a human).
#[derive(Debug, Default)]
pub(crate) struct Visibility {
    hidden: BTreeSet<ObjectId>,
}

impl Visibility {
    /// Everything is seen (what a human gets: her rights decide the rest).
    pub(crate) fn all() -> Self {
        Self::default()
    }

    /// The hidden groups for an asker: nothing for a human, else every sensitive group and every group with an admin role held.
    ///
    /// # Errors
    /// `Storage`; `Unavailable(People)` when the role book cannot say which roles are admin roles (asked only for a non-human).
    pub(crate) async fn of(store: &Store, human: bool, book: &dyn RoleBook) -> Result<Self> {
        if human {
            return Ok(Self::all());
        }
        let admin = roles::admin_texts(book).await?;
        let c = store.read().await;
        let mut hidden = BTreeSet::new();
        for r in c
            .query("SELECT id, sensitive FROM group_group", vec![])
            .await?
        {
            if get_bool(&r, 1)? {
                hidden.insert(get_id(&r, 0)?);
            }
        }
        for r in c
            .query(
                "SELECT grp, role FROM group_membership WHERE until IS NULL AND role IS NOT NULL",
                vec![],
            )
            .await?
        {
            if get_opt_text(&r, 1)?.is_some_and(|t| admin.contains(&t)) {
                hidden.insert(get_id(&r, 0)?);
            }
        }
        Ok(Self { hidden })
    }

    /// Whether the group is hidden from the asker.
    pub(crate) fn hides(&self, group: ObjectId) -> bool {
        self.hidden.contains(&group)
    }

    /// `Ok` for a group the asker may know of; else the contract's `NotFound`, the same word as for a group that does not exist.
    ///
    /// # Errors
    /// `NotFound`.
    pub(crate) fn check(&self, group: ObjectId) -> Result<()> {
        if self.hides(group) {
            Err(no_group(group))
        } else {
            Ok(())
        }
    }
}
