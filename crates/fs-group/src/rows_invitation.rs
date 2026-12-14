//! An invitation as a row: the columns to select, the row to the contract's `Invitation`, the values of a new row, the reads by key.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_invitation`). The state word is read through the state objects
//! of `invitation_status`; the stored state is the answer, how it reads at a time is the business of those objects.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{Invitation, Result};
use turso::Value;

use crate::codec::{
    get_id, get_int, get_opt_int, get_opt_text, get_text, get_utc, id_value, int, opt_int,
    opt_text, person_of, person_values, text,
};
use crate::tx::Tx;
use crate::{invitation_status, roles};

/// The columns in the order `read` expects; the empty columns complete `person_of`.
pub const SELECT: &str = "SELECT i.id, i.grp, i.invitee_id, i.invitee_art, NULL, i.role, i.state, i.expires, \
    i.invited_by, i.invited_by_art, NULL, i.sent, i.answered, o.rev \
    FROM group_invitation i JOIN objects o ON o.id = i.id \
    JOIN group_group g ON g.id = i.grp JOIN objects og ON og.id = g.id";

/// Only invitations of a group that is out of the trash.
pub const LIVING: &str = "og.deleted IS NULL";

/// Read one row of [`SELECT`]; the state is the STORED one.
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<Invitation> {
    Ok(Invitation {
        id: get_id(r, 0)?,
        revision: Revision(u64::try_from(get_int(r, 13)?).unwrap_or(0)),
        group: get_id(r, 1)?,
        invitee: person_of(r, 2)?,
        role: roles::of_text(get_opt_text(r, 5)?)?,
        state: invitation_status::of_word(&get_text(r, 6)?)?.state(),
        expires: get_opt_int(r, 7)?.map(Utc::from_millis),
        invited_by: person_of(r, 8)?,
        sent: get_utc(r, 11)?,
        answered: get_opt_int(r, 12)?.map(Utc::from_millis),
    })
}

/// The values of a new invitation in the column order of `group_invitation`.
pub fn values(i: &Invitation) -> Result<Vec<Value>> {
    let [pid, part, _] = person_values(&i.invitee)?;
    let [bid, bart, _] = person_values(&i.invited_by)?;
    Ok(vec![
        id_value(i.id),
        id_value(i.group),
        pid,
        part,
        opt_text(roles::text_of(i.role.as_ref()).as_deref()),
        text(invitation_status::of(i.state).word()),
        opt_int(i.expires.map(|u| u.millis())),
        bid,
        bart,
        int(i.sent.millis()),
        opt_int(i.answered.map(|u| u.millis())),
    ])
}

/// An invitation by id, whatever its state; `None` when there is none (or its group is in the trash).
///
/// # Errors
/// `Storage`.
pub async fn load(c: &Tx<'_>, id: ObjectId) -> Result<Option<Invitation>> {
    let sql = format!("{SELECT} WHERE i.id = ? AND {LIVING}");
    c.query(&sql, vec![id_value(id)])
        .await?
        .first()
        .map(read)
        .transpose()
}

/// The invitations of a group, newest first (a living group only).
///
/// # Errors
/// `Storage`.
pub async fn of_group(c: &Tx<'_>, group: ObjectId) -> Result<Vec<Invitation>> {
    let sql = format!("{SELECT} WHERE i.grp = ? AND {LIVING} ORDER BY i.sent DESC, i.id DESC");
    c.query(&sql, vec![id_value(group)])
        .await?
        .iter()
        .map(read)
        .collect()
}

/// The invitations of a person, newest first, of groups out of the trash.
///
/// # Errors
/// `Storage`.
pub async fn of_invitee(c: &Tx<'_>, who: &PersonRef) -> Result<Vec<Invitation>> {
    let [pid, part, _] = person_values(who)?;
    let sql = format!(
        "{SELECT} WHERE i.invitee_id = ? AND i.invitee_art = ? AND {LIVING} ORDER BY i.sent DESC, i.id DESC"
    );
    c.query(&sql, vec![pid, part])
        .await?
        .iter()
        .map(read)
        .collect()
}
