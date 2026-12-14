//! Reading the log: the history of one group and the change stream of all groups the asker may read.
//!
//! Pattern: Query object (the cursor is the id of the last entry given; ids of the layer only grow, so "after the cursor" is
//! "newer"). The history needs `Read` at the group; the stream shows only what the asker may read, and tells an edge once.

use fs_kernel_group_directory::groups::shared::{ObjectId, Page, Place};
use fs_kernel_group_directory::groups::{Change, Error, HistoryEntry, Result, Right};

use crate::asker::Asker;
use crate::codec::{get_text, id_value, text};
use crate::history::{Logged, read};
use crate::rows;
use crate::tx::Tx;

const COLUMNS: &str =
    "SELECT a.id, a.actor_id, a.actor_art, a.actor_abzug, a.at, a.object FROM activity a";

/// The cursor that stands before every entry.
const START: &str = "0";

fn after_of(after: Option<&Place>) -> String {
    after.map_or_else(|| START.to_owned(), |p| p.0.clone())
}

/// The log of `group`, oldest first, `size` per page (at least one).
///
/// # Errors
/// `NotFound` (unknown, trashed, or hidden from an AI), `Forbidden(Read)`.
pub async fn history(
    c: &Tx<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<HistoryEntry>> {
    let row = a.open(c, group).await?;
    if !a.can_read(c, &row).await? {
        return Err(Error::Forbidden {
            group,
            right: Right::Read,
        });
    }
    let size = size.max(1);
    let sql = format!("{COLUMNS} WHERE a.object = ? AND a.id > ? ORDER BY a.id LIMIT 200");
    let mut cursor = after_of(after);
    let mut found = Vec::new();
    loop {
        let batch = read(c, &sql, vec![id_value(group), text(&cursor)]).await?;
        let last_batch = batch.len() < 200;
        for logged in batch {
            cursor.clone_from(&logged.id);
            // An entry that names a group hidden from the asker (the other end of an edge) is left out.
            if !logged.other().is_some_and(|o| a.hides(o)) {
                found.push(logged);
            }
        }
        if found.len() > size || last_batch {
            break;
        }
    }
    let more = found.len() > size;
    found.truncate(size);
    let next = more
        .then(|| found.last().map(|l| Place(l.id.clone())))
        .flatten();
    Ok(Page {
        items: found.into_iter().map(|l| l.entry).collect(),
        next,
    })
}

/// What changed since `since` (`None` = from now on: nothing yet, and the cursor of now), oldest first, only what the asker may read.
///
/// # Errors
/// `Storage`.
pub async fn changes(
    c: &Tx<'_>,
    a: &Asker<'_>,
    since: Option<&Place>,
    size: usize,
) -> Result<Page<Change>> {
    let Some(since) = since else {
        let rows = c
            .query(
                "SELECT max(id) FROM activity WHERE object IN (SELECT id FROM group_group)",
                vec![],
            )
            .await?;
        let high = match rows.first() {
            Some(r) => get_text(r, 0).unwrap_or_else(|_| START.to_owned()),
            None => START.to_owned(),
        };
        return Ok(Page {
            items: Vec::new(),
            next: Some(Place(high)),
        });
    };
    let size = size.max(1);
    let mut cursor = since.0.clone();
    let mut items = Vec::new();
    loop {
        let sql = format!(
            "{COLUMNS} WHERE a.id > ? AND a.object IN (SELECT id FROM group_group) ORDER BY a.id LIMIT 200"
        );
        let batch = read(c, &sql, vec![text(&cursor)]).await?;
        let last_batch = batch.len() < 200;
        for logged in batch {
            cursor.clone_from(&logged.id);
            if let Some(change) = shown(c, a, &logged).await? {
                items.push(Change {
                    at: logged.entry.at,
                    kind: change,
                });
                if items.len() == size {
                    return Ok(Page {
                        items,
                        next: Some(Place(cursor)),
                    });
                }
            }
        }
        if last_batch {
            return Ok(Page {
                items,
                next: Some(Place(cursor)),
            });
        }
    }
}

/// The change of an entry when the asker may read the group (and the other end of an edge), else `None`.
async fn shown(
    c: &Tx<'_>,
    a: &Asker<'_>,
    logged: &Logged,
) -> Result<Option<fs_kernel_group_directory::groups::ChangeKind>> {
    let Some(change) = logged.change() else {
        return Ok(None);
    };
    for g in std::iter::once(logged.object).chain(logged.other()) {
        match rows::load(c, g).await? {
            Some(row) if a.can_read(c, &row).await? => {}
            _ => return Ok(None),
        }
    }
    Ok(Some(change))
}
