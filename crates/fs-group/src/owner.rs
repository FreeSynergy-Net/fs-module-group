//! The first owner: `create` makes the asking person the owner of the new group (a membership with the role `owner`).
//!
//! Pattern: Factory (one function builds the row of the first membership; the other ways to join come with `GroupMemberships`).
//! The membership is an object of its own (envelope, type `Relationship`) in the same transaction as the group.

use fs_kernel_group_directory::groups::role_owner;
use fs_kernel_group_directory::groups::shared::{BasicValue, ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{HistoryKind, Result};
use fs_objects::v5::envelope;

use crate::as2::MEMBERSHIP_TYPE;
use crate::codec::{adapt, art_word, id_value, int, opt_text, text};
use crate::history;
use crate::registry::MEMBERSHIP;
use crate::tx::Tx;

/// Write the owner membership of `group` for `who`, inside the caller's transaction.
///
/// # Errors
/// `Storage` when an id cannot be made or a row does not fit.
pub async fn first_owner(
    c: &Tx<'_>,
    group: ObjectId,
    group_name: &str,
    who: &PersonRef,
    now: i64,
) -> Result<()> {
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, MEMBERSHIP_TYPE, group_name, who, now)
        .await
        .map_err(adapt)?;
    c.insert(
        &MEMBERSHIP,
        vec![
            id_value(id),
            id_value(group),
            text(&who.id.canonical()),
            text(art_word(who.art)?),
            opt_text(Some(&role_owner().0.canonical())),
            int(now),
            fs_objects::v5::codec::opt_int(None),
            text(&who.id.canonical()),
            fs_objects::v5::codec::opt_int(None),
            int(1),
        ],
    )
    .await?;
    let entry = HistoryKind::MemberAdded {
        person: who.clone(),
        role: Some(role_owner()),
    };
    history::append(c, group, who, now, &entry).await
}
