//! The trash: `delete` puts a group away with everything that hangs on it, `restore` brings it back.
//!
//! Pattern: Transaction script over the envelope's trash (compare-and-set, deadline). The memberships need no extra step:
//! they are children of the group, hidden while the group is in the trash and there again when it is restored (the
//! aggregate goes as one). The period is the layer's `trash_days` (30 days unless the person sets another), the same
//! length as `TRASH_MS` of the contract.

use fs_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_group_directory::groups::{Deleted, Error, Group, HistoryKind, Level, Result, Right};
use fs_lib_group_nesting::DepthLimit;
use fs_objects::v5::envelope;
use fs_objects::v5::error::Error as LayerError;

use crate::codec::{adapt, no_group};
use crate::rows::load;
use crate::standing::{self, need};
use crate::tx::Tx;
use crate::{history, restore_edges};

/// Delete a group: it goes to the trash with its memberships, restorable until the end of the period.
///
/// # Errors
/// `NotFound` (unknown, or in the trash already), `Forbidden(Manage)`, `Changed`.
pub async fn delete(
    c: Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
) -> Result<Deleted> {
    let r = delete_in(&c, actor, now, id, expected).await;
    c.finish(r).await
}

async fn delete_in(
    c: &Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
) -> Result<Deleted> {
    match load(c, id).await? {
        Some(row) if row.deleted.is_none() => {}
        _ => return Err(no_group(id)),
    }
    need(c, id, actor, Right::Manage).await?;
    // Every local group has an owner, and a manager may not delete a group that has one (rules_owner of the contract).
    if standing::level(c, id, actor).await? != Level::Owner {
        return Err(Error::Forbidden {
            group: id,
            right: Right::Manage,
        });
    }
    let (_, until) = envelope::trash(c.inner(), id, expected, now)
        .await
        .map_err(adapt)?;
    // The edges are not in force while the group is away (they are not loaded); its open requests are withdrawn.
    crate::nest_write::withdraw_open(
        c,
        now,
        "child = ? OR parent = ?",
        vec![crate::codec::id_value(id), crate::codec::id_value(id)],
    )
    .await?;
    history::append(c, id, actor, now, &HistoryKind::Deleted).await?;
    Ok(Deleted {
        id,
        restorable_until: Utc::from_millis(until),
    })
}

/// Bring a group back while its period lasts.
///
/// # Errors
/// `NotRestorable` (unknown, not in the trash, or the period is over), `Forbidden(Manage)`.
pub async fn restore(
    c: Tx<'_>,
    limit: DepthLimit,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
) -> Result<Group> {
    let r = restore_in(&c, limit, actor, now, id).await;
    c.finish(r).await
}

async fn restore_in(
    c: &Tx<'_>,
    limit: DepthLimit,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
) -> Result<Group> {
    match load(c, id).await? {
        Some(row) if row.deleted.is_some() => {}
        _ => return Err(Error::NotRestorable(id)),
    }
    need(c, id, actor, Right::Manage).await?;
    match envelope::untrash(c.inner(), id, now).await {
        Ok(_) => {}
        Err(LayerError::NotFound(_)) => return Err(Error::NotRestorable(id)),
        Err(e) => return Err(adapt(e)),
    }
    history::append(c, id, actor, now, &HistoryKind::Restored).await?;
    restore_edges::recheck(c, limit, actor, now, id).await?;
    load(c, id)
        .await?
        .map(|row| row.group)
        .ok_or(Error::NotRestorable(id))
}
