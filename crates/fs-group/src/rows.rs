//! A group as a row: the columns to select, the row to the contract's `Group`, the `Group` to the row's values.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_group`; the rest of the module speaks `Group`).

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{Group, GroupSummary, Result};
use fs_kernel_group_directory::reference_of;
use turso::Value;

use crate::codec::{
    boolean, get_bool, get_id, get_int, get_opt_int, get_opt_text, get_text, get_utc, id_value,
    int, mode_of, mode_word, opt_text, person_of, text, visibility_of, visibility_word,
};
use fs_kernel_group_directory::groups::shared::Utc;

/// The columns of a group in the order `read` expects: the table, then revision, trash and owner of the envelope.
pub const SELECT: &str = "SELECT g.id, g.name, g.kind, g.description, g.default_mode, g.visibility, g.sensitive, g.mirror, \
    g.created, g.updated, o.rev, o.deleted, o.purge_after, o.attributed_to_id, o.attributed_to_art, o.attributed_to_abzug \
    FROM group_group g JOIN objects o ON o.id = g.id";

/// A group row with what the envelope says of its trash state.
pub struct Row {
    pub group: Group,
    pub deleted: Option<i64>,
    pub purge_after: Option<i64>,
}

/// Read one row of [`SELECT`].
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<Row> {
    let id = get_id(r, 0)?;
    Ok(Row {
        group: Group {
            id,
            reference: reference_of(id),
            revision: Revision(u64::try_from(get_int(r, 10)?).unwrap_or(0)),
            name: get_text(r, 1)?,
            kind: get_opt_text(r, 2)?,
            description: get_opt_text(r, 3)?,
            default_mode: mode_of(&get_text(r, 4)?)?,
            visibility: visibility_of(&get_text(r, 5)?)?,
            sensitive: get_bool(r, 6)?,
            mirror: get_bool(r, 7)?,
            created: get_utc(r, 8)?,
            created_by: person_of(r, 13)?,
            updated: get_utc(r, 9)?,
        },
        deleted: get_opt_int(r, 11)?,
        purge_after: get_opt_int(r, 12)?,
    })
}

/// The values of a group in the column order of `group_group`.
#[must_use]
pub fn values(g: &Group) -> Vec<Value> {
    vec![
        id_value(g.id),
        text(&g.name),
        opt_text(g.kind.as_deref()),
        opt_text(g.description.as_deref()),
        text(mode_word(g.default_mode)),
        text(visibility_word(g.visibility)),
        boolean(g.sensitive),
        boolean(g.mirror),
        int(g.created.millis()),
        int(g.updated.millis()),
    ]
}

/// The list row of a group; `direct_members` is what the caller may show (`None` where the asker may not see the members).
#[must_use]
pub fn summary(row: &Row, direct_members: Option<u32>) -> GroupSummary {
    let g = &row.group;
    GroupSummary {
        id: g.id,
        reference: g.reference.clone(),
        revision: g.revision,
        name: g.name.clone(),
        kind: g.kind.clone(),
        default_mode: g.default_mode,
        parents: 0,
        children: 0,
        direct_members,
        sensitive: g.sensitive,
        mirror: g.mirror,
        restorable_until: row
            .purge_after
            .filter(|_| row.deleted.is_some())
            .map(Utc::from_millis),
    }
}

/// The row of a group, living or trashed; `None` when there is no such group.
///
/// # Errors
/// `Storage` for the engine or a damaged row.
pub async fn load(c: &crate::tx::Tx<'_>, id: ObjectId) -> Result<Option<Row>> {
    let sql = format!("{SELECT} WHERE g.id = ?");
    c.query(&sql, vec![id_value(id)])
        .await?
        .first()
        .map(read)
        .transpose()
}
