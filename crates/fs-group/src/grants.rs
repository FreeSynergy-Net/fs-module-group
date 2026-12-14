//! A grant as a row: select, read, write, end. The stored words of a right are mapped here and nowhere else.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_grant` and the words of a right; the rest of the module
//! speaks `Grant`). A grant is in force while `until` is empty; revoking ends it and keeps the row.

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{Error, Grant, InForce, Result, Right, StorageKind};
use turso::Value;

use crate::codec::{
    get_id, get_int, get_text, get_utc, id_value, int, opt_int, person_of, person_values, text,
};
use crate::registry::GRANT;
use crate::tx::Tx;

/// The stored word of each right (the same list as the column).
const WORDS: [(Right, &str); 4] = [
    (Right::Read, "read"),
    (Right::AddMembers, "add_members"),
    (Right::RemoveMembers, "remove_members"),
    (Right::Manage, "manage"),
];

/// The stored word of a right.
#[must_use]
pub fn word(r: Right) -> &'static str {
    WORDS
        .iter()
        .find(|(x, _)| *x == r)
        .map_or("read", |(_, w)| w)
}

/// The right of a stored word.
pub fn of_word(w: &str) -> Result<Right> {
    WORDS
        .iter()
        .find(|(_, x)| *x == w)
        .map(|(r, _)| *r)
        .ok_or(Error::Storage(StorageKind::Corrupt))
}

/// The columns of a grant in the order `read` expects (the empty columns complete the three-column persons of the layer).
pub const SELECT: &str = "SELECT x.id, x.grp, x.holder_id, x.holder_art, NULL, x.right, x.granted_by, x.granted_by_art, NULL, \
    x.granted, o.rev FROM group_grant x JOIN objects o ON o.id = x.id";

/// Read one row of [`SELECT`].
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<Grant> {
    Ok(Grant {
        id: get_id(r, 0)?,
        revision: Revision(u64::try_from(get_int(r, 10)?).unwrap_or(0)),
        group: get_id(r, 1)?,
        holder: person_of(r, 2)?,
        right: of_word(&get_text(r, 5)?)?,
        granted_by: person_of(r, 6)?,
        granted: get_utc(r, 9)?,
        in_force: InForce::Yes,
    })
}

/// The grants in force at `group`, oldest first.
///
/// # Errors
/// `Storage`.
pub async fn of_group(c: &Tx<'_>, group: ObjectId) -> Result<Vec<Grant>> {
    let sql = format!("{SELECT} WHERE x.grp = ? AND x.until IS NULL ORDER BY x.granted, x.id");
    c.query(&sql, vec![id_value(group)])
        .await?
        .iter()
        .map(read)
        .collect()
}

/// The grant `id` in force.
///
/// # Errors
/// `Storage`.
pub async fn load(c: &Tx<'_>, id: ObjectId) -> Result<Option<Grant>> {
    let sql = format!("{SELECT} WHERE x.id = ? AND x.until IS NULL");
    c.query(&sql, vec![id_value(id)])
        .await?
        .first()
        .map(read)
        .transpose()
}

/// Write a new grant row (its envelope is already in).
///
/// # Errors
/// `Storage`.
pub async fn insert(c: &Tx<'_>, g: &Grant) -> Result<()> {
    let [hid, hart, _] = person_values(&g.holder)?;
    let [bid, bart, _] = person_values(&g.granted_by)?;
    let values: Vec<Value> = vec![
        id_value(g.id),
        id_value(g.group),
        hid,
        hart,
        text(word(g.right)),
        bid,
        bart,
        int(g.granted.millis()),
        opt_int(None),
    ];
    c.insert(&GRANT, values).await
}

/// End a grant (the row stays).
///
/// # Errors
/// `Storage`.
pub async fn end(c: &Tx<'_>, id: ObjectId, now: i64) -> Result<()> {
    c.exec(
        "UPDATE group_grant SET until = ? WHERE id = ?",
        vec![int(now), id_value(id)],
    )
    .await
    .map(|_| ())
}
