//! A membership as a row: the columns to select, the row to the contract's `Membership`, the values of a new row.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_membership`; the rest of the module speaks `Membership`).
//! A membership is visible only while its group lives: every select joins the group and its envelope and asks for
//! `deleted IS NULL`, so the memberships of a trashed group are hidden without being touched and are back with `restore`.
//!
//! `sequence`: the number of the row in its group, 1 for the first owner, then the highest number of the group plus one
//! (counting former members, so a number is never used twice, also not after leaving and joining again). It is the stable
//! order of the lists and their cursor, because `since` can be the same millisecond for two rows.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision};
use fs_kernel_group_directory::groups::{Membership, Result, RoleRef};
use turso::Value;

use crate::codec::{
    get_id, get_int, get_opt_text, get_utc, id_value, int, opt_int, opt_text, person_of,
    person_values,
};
use crate::roles;

/// The columns of a membership in the order `read` expects. The two `NULL`/`'person'` columns complete the three-column
/// person of the layer (`added_by` is stored as the person's IRI only, its art is `person`; no frozen copy `abzug`).
pub const SELECT: &str = "SELECT m.id, m.grp, m.person_id, m.person_art, NULL, m.role, m.since, m.until, \
    m.added_by, 'person', NULL, m.from_invitation, m.sequence, o.rev \
    FROM group_membership m JOIN objects o ON o.id = m.id \
    JOIN group_group g ON g.id = m.grp JOIN objects og ON og.id = g.id";

/// Only memberships of a group that is not in the trash.
pub const LIVING: &str = "og.deleted IS NULL";

/// A membership row and its number in the group.
pub struct Row {
    pub membership: Membership,
    pub sequence: i64,
}

/// Read one row of [`SELECT`].
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<Row> {
    let id = get_id(r, 0)?;
    let mut m = Membership::new(
        id,
        Revision(u64::try_from(get_int(r, 13)?).unwrap_or(0)),
        get_id(r, 1)?,
        person_of(r, 2)?,
        get_utc(r, 6)?,
        person_of(r, 8)?,
    );
    m.role = roles::of_text(get_opt_text(r, 5)?)?;
    m.until = crate::codec::get_opt_int(r, 7)?
        .map(fs_kernel_group_directory::groups::shared::Utc::from_millis);
    m.from_invitation = match r.get(11) {
        Some(Value::Null) | None => None,
        _ => Some(get_id(r, 11)?),
    };
    Ok(Row {
        membership: m,
        sequence: get_int(r, 12)?,
    })
}

/// A membership about to be written: who joins which group, with which role, when, who added her, and the invitation she came by.
pub struct New<'a> {
    pub id: ObjectId,
    pub group: ObjectId,
    pub person: &'a PersonRef,
    pub role: Option<&'a RoleRef>,
    pub since: i64,
    pub by: &'a PersonRef,
    pub sequence: i64,
    pub from_invitation: Option<ObjectId>,
}

/// The values of a new membership in the column order of `group_membership`.
pub fn values(m: &New<'_>) -> Result<Vec<Value>> {
    let [pid, part, _] = person_values(m.person)?;
    Ok(vec![
        id_value(m.id),
        id_value(m.group),
        pid,
        part,
        opt_text(roles::text_of(m.role).as_deref()),
        int(m.since),
        opt_int(None),
        crate::codec::text(&m.by.id.canonical()),
        m.from_invitation.map_or(Value::Null, id_value),
        int(m.sequence),
    ])
}

use fs_kernel_group_directory::groups::shared::BasicValue as _;
