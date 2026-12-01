//! The trash: `delete` puts a group away with everything that hangs on it, `restore` brings it back.
//!
//! Pattern: Transaction script over the envelope's trash (compare-and-set, deadline). The memberships need no extra step:
//! they are children of the group, hidden while the group is in the trash and there again when it is restored (the
//! aggregate goes as one). The period is the layer's `trash_days` (30 days unless the person sets another), the same
//! length as `TRASH_MS` of the contract.

use fs_group_directory::groups::shared::{ObjectId, Revision, Utc};
use fs_group_directory::groups::{Deleted, Error, Group, Result};
use fs_objects::v5::envelope;
use fs_objects::v5::error::Error as LayerError;

use crate::codec::{adapt, no_group};
use crate::rows::load;
use crate::tx::Tx;

/// Delete a group: it goes to the trash with its memberships, restorable until the end of the period.
///
/// # Errors
/// `NotFound` (unknown, or in the trash already), `Changed`.
pub async fn delete(c: Tx<'_>, now: i64, id: ObjectId, expected: Revision) -> Result<Deleted> {
    let r = delete_in(&c, now, id, expected).await;
    c.finish(r).await
}

async fn delete_in(c: &Tx<'_>, now: i64, id: ObjectId, expected: Revision) -> Result<Deleted> {
    match load(c, id).await? {
        Some(row) if row.deleted.is_none() => {}
        _ => return Err(no_group(id)),
    }
    let (_, until) = envelope::trash(c.inner(), id, expected, now)
        .await
        .map_err(adapt)?;
    Ok(Deleted {
        id,
        restorable_until: Utc::from_millis(until),
    })
}

/// Bring a group back while its period lasts.
///
/// # Errors
/// `NotRestorable` (unknown, not in the trash, or the period is over).
pub async fn restore(c: Tx<'_>, now: i64, id: ObjectId) -> Result<Group> {
    let r = restore_in(&c, now, id).await;
    c.finish(r).await
}

async fn restore_in(c: &Tx<'_>, now: i64, id: ObjectId) -> Result<Group> {
    match load(c, id).await? {
        Some(row) if row.deleted.is_some() => {}
        _ => return Err(Error::NotRestorable(id)),
    }
    match envelope::untrash(c.inner(), id, now).await {
        Ok(_) => {}
        Err(LayerError::NotFound(_)) => return Err(Error::NotRestorable(id)),
        Err(e) => return Err(adapt(e)),
    }
    load(c, id)
        .await?
        .map(|row| row.group)
        .ok_or(Error::NotRestorable(id))
}
