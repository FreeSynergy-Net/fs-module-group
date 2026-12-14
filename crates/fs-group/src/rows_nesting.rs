//! An edge as a row: the columns to select, the row to the contract's `Nesting`, the values of a new row.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_nesting`; the rest of the module speaks `Nesting`).
//! An edge is in force while `until` is empty and both of its groups live; the mode word is read through the mode objects.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision};
use fs_kernel_group_directory::groups::{Nesting, Result};
use turso::Value;

use crate::codec::{
    get_id, get_int, get_opt_text, get_utc, id_value, int, opt_int, opt_text, person_of,
    person_values, text,
};
use crate::edge_mode;

/// The columns of an edge in the order `read` expects; the empty third person column completes `person_of`.
pub const SELECT: &str = "SELECT n.id, n.child, n.parent, n.mode, n.linked, n.linked_by, n.linked_by_art, NULL, \
    n.approved_by, n.approved_by_art, NULL, o.rev \
    FROM group_nesting n JOIN objects o ON o.id = n.id \
    JOIN objects oc ON oc.id = n.child JOIN objects op ON op.id = n.parent";

/// Only edges in force: not removed, both groups out of the trash.
pub const IN_FORCE: &str = "n.until IS NULL AND oc.deleted IS NULL AND op.deleted IS NULL";

/// Read one row of [`SELECT`].
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<Nesting> {
    let approved_by = match get_opt_text(r, 8)? {
        Some(_) => Some(person_of(r, 8)?),
        None => None,
    };
    Ok(Nesting {
        id: get_id(r, 0)?,
        revision: Revision(u64::try_from(get_int(r, 11)?).unwrap_or(0)),
        child: get_id(r, 1)?,
        parent: get_id(r, 2)?,
        mode: edge_mode::of_word(&crate::codec::get_text(r, 3)?)?.contract(),
        linked: get_utc(r, 4)?,
        linked_by: person_of(r, 5)?,
        approved_by,
    })
}

/// The values of a new edge in the column order of `group_nesting`.
pub fn values(e: &Nesting) -> Result<Vec<Value>> {
    let [lid, lart, _] = person_values(&e.linked_by)?;
    let (aid, aart) = approver(e.approved_by.as_ref())?;
    Ok(vec![
        id_value(e.id),
        id_value(e.child),
        id_value(e.parent),
        text(edge_mode::of(e.mode).word()),
        int(e.linked.millis()),
        lid,
        lart,
        aid,
        aart,
        opt_int(None),
    ])
}

/// The two columns of an optional person (id, kind).
pub fn approver(p: Option<&PersonRef>) -> Result<(Value, Value)> {
    Ok(match p {
        Some(p) => {
            let [id, art, _] = person_values(p)?;
            (id, art)
        }
        None => (opt_text(None), opt_text(None)),
    })
}

/// The edge `id` in force; `None` when there is none.
///
/// # Errors
/// `Storage`.
pub async fn load(c: &crate::tx::Tx<'_>, id: ObjectId) -> Result<Option<Nesting>> {
    let sql = format!("{SELECT} WHERE n.id = ? AND {IN_FORCE}");
    c.query(&sql, vec![id_value(id)])
        .await?
        .first()
        .map(read)
        .transpose()
}

/// The edge of this pair in force; `None` when there is none.
///
/// # Errors
/// `Storage`.
pub async fn of_pair(
    c: &crate::tx::Tx<'_>,
    child: ObjectId,
    parent: ObjectId,
) -> Result<Option<Nesting>> {
    let sql = format!("{SELECT} WHERE n.child = ? AND n.parent = ? AND {IN_FORCE}");
    c.query(&sql, vec![id_value(child), id_value(parent)])
        .await?
        .first()
        .map(read)
        .transpose()
}
