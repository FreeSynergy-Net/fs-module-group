//! The list of groups: name order, pages by cursor, text search, trash, "only groups this person is in".
//!
//! Pattern: Query object (the SQL is built from the typed query; values are bound, never pasted). Order: the lower-cased
//! name (Unicode, from the envelope's `name_sort`), then the id; the cursor is that pair. The text is looked for in name
//! and kind in Rust (Unicode lower-casing, never SQL `lower()`): the list of groups of one person is small.

use fs_group_directory::groups::shared::{ObjectId, Page, Place};
use fs_group_directory::groups::{
    GroupQuery, GroupSummary, ParentFilter, Result, Visibility, role_manager, role_owner,
};
use turso::Value;

use crate::codec::{get_int, get_opt_text, id_value, no_group, text};
use crate::rows::{Row, SELECT, load, read, summary};
use crate::tx::Tx;
use fs_group_directory::groups::shared::{BasicValue, PersonRef};

/// The cursor key of a row: lower-cased name, a NUL, the id text.
fn key_of(row: &Row) -> String {
    format!(
        "{}\0{}",
        row.group.name.to_lowercase(),
        fs_objects::v5::codec::id_text(row.group.id)
    )
}

fn matches(row: &Row, needle: &str) -> bool {
    needle.is_empty()
        || row.group.name.to_lowercase().contains(needle)
        || row
            .group
            .kind
            .as_ref()
            .is_some_and(|k| k.to_lowercase().contains(needle))
}

/// What the asker may see of the members: the number is shown where the group's `visibility` lets her see them.
async fn members_seen(c: &Tx<'_>, row: &Row, actor: &PersonRef) -> Result<Option<u32>> {
    let id = row.group.id;
    let mine: Vec<Option<String>> = c
        .query(
            "SELECT role FROM group_membership WHERE grp = ? AND person_id = ? AND until IS NULL",
            vec![id_value(id), text(&actor.id.canonical())],
        )
        .await?
        .iter()
        .map(|r| get_opt_text(r, 0))
        .collect::<Result<_>>()?;
    let may = match row.group.visibility {
        Visibility::Everyone => true,
        Visibility::Members => !mine.is_empty(),
        Visibility::Managers => mine
            .iter()
            .flatten()
            .any(|r| *r == role_owner().0.canonical() || *r == role_manager().0.canonical()),
    };
    if !may {
        return Ok(None);
    }
    let n = c
        .query(
            "SELECT count(*) FROM group_membership WHERE grp = ? AND until IS NULL",
            vec![id_value(id)],
        )
        .await?;
    let n = n.first().map_or(Ok(0), |r| get_int(r, 0))?;
    Ok(Some(u32::try_from(n).unwrap_or(u32::MAX)))
}

/// The groups of a query, by name then id, `size` per page (at least one).
///
/// # Errors
/// `NotFound` for `ChildrenOf` an unknown group; `Storage` for the engine or a damaged row.
pub async fn list(
    c: &Tx<'_>,
    actor: &PersonRef,
    q: &GroupQuery,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<GroupSummary>> {
    if let ParentFilter::ChildrenOf(id) = q.parent {
        // Stage 1 has no nesting: a known group has no children, an unknown one is NotFound like everywhere.
        return match load(c, id).await? {
            Some(r) if r.deleted.is_none() => Ok(Page {
                items: Vec::new(),
                next: None,
            }),
            _ => Err(no_group(id)),
        };
    }
    let mut sql = format!("{SELECT} WHERE 1 = 1");
    let mut params: Vec<Value> = Vec::new();
    if !q.include_deleted {
        sql.push_str(" AND o.deleted IS NULL");
    }
    if let Some(p) = &q.member {
        sql.push_str(" AND EXISTS (SELECT 1 FROM group_membership m WHERE m.grp = g.id AND m.person_id = ? AND m.until IS NULL)");
        params.push(text(&p.id.canonical()));
    }
    if let Some(Place(cursor)) = after {
        let (name, id) = cursor.split_once('\0').unwrap_or((cursor, ""));
        sql.push_str(" AND (o.name_sort > ? OR (o.name_sort = ? AND g.id > ?))");
        params.extend([text(name), text(name), text(id)]);
    }
    sql.push_str(" ORDER BY o.name_sort, g.id");
    let needle = q.text.to_lowercase();
    let size = size.max(1);
    let mut rows = Vec::new();
    for r in c.query(&sql, params).await? {
        let row = read(&r)?;
        if matches(&row, &needle) {
            rows.push(row);
        }
    }
    let more = rows.len() > size;
    rows.truncate(size);
    let next = more
        .then(|| rows.last().map(|r| Place(key_of(r))))
        .flatten();
    let mut items = Vec::new();
    for row in &rows {
        items.push(summary(row, members_seen(c, row, actor).await?));
    }
    Ok(Page { items, next })
}

/// One living group by id, `None` for an unknown or trashed one.
///
/// # Errors
/// `Storage` for the engine or a damaged row.
pub async fn get(c: &Tx<'_>, id: ObjectId) -> Result<Option<fs_group_directory::groups::Group>> {
    Ok(load(c, id)
        .await?
        .filter(|r| r.deleted.is_none())
        .map(|r| r.group))
}
