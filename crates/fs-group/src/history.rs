//! The log of a group: one entry per write, appended in the writer's own transaction, read back oldest first.
//!
//! Pattern: Transaction script over the layer's typed log (`fs_objects::v5::log`): the entry is an `activity` row of the group's
//! object with its typed changes, written by [`append`] inside the unit of work of the write, so a write and its entry stand or
//! fall together. The log is append-only: nothing here updates or deletes an entry. An edge entry stands in the log of BOTH groups.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Utc};
use fs_kernel_group_directory::groups::{ChangeKind, HistoryEntry, HistoryKind, Result};
use fs_objects::v5::log;

use crate::codec::{adapt, get_id, get_int, get_text, person_of};
use crate::history_codec::{decode, encode};
use crate::nest_write::Pair;
use crate::tx::Tx;

/// Append the entry `kind` to the log of `group`.
///
/// # Errors
/// `Storage`.
pub async fn append(
    c: &Tx<'_>,
    group: ObjectId,
    actor: &PersonRef,
    now: i64,
    kind: &HistoryKind,
) -> Result<()> {
    write(c, group, actor, now, kind, None).await
}

/// Append an edge entry to the log of both groups; `entry` says what the entry is for the group at the other end.
///
/// # Errors
/// `Storage`.
pub async fn append_edge(
    c: &Tx<'_>,
    pair: Pair,
    actor: &PersonRef,
    now: i64,
    entry: impl Fn(ObjectId) -> HistoryKind,
) -> Result<()> {
    write(c, pair.child, actor, now, &entry(pair.parent), Some(pair)).await?;
    write(c, pair.parent, actor, now, &entry(pair.child), Some(pair)).await
}

async fn write(
    c: &Tx<'_>,
    group: ObjectId,
    actor: &PersonRef,
    now: i64,
    kind: &HistoryKind,
    edge: Option<Pair>,
) -> Result<()> {
    let (activity, changes) = encode(kind, edge);
    log::log(c.inner(), group, activity, actor, now, &changes)
        .await
        .map_err(adapt)
}

/// One stored entry: where it stands in the log (its id is the cursor), whose log it is, and what it says.
pub struct Logged {
    pub id: String,
    pub object: ObjectId,
    pub entry: HistoryEntry,
    pub edge: Option<Pair>,
}

impl Logged {
    /// What the change stream says of this entry; `None` for the second copy of an edge entry (the stream tells an edge once, from
    /// the log of the child).
    #[must_use]
    pub fn change(&self) -> Option<ChangeKind> {
        let g = self.object;
        if self.edge.is_some_and(|p| p.child != g) {
            return None;
        }
        let edge = self.edge.unwrap_or(Pair {
            child: g,
            parent: g,
        });
        Some(match self.entry.kind {
            HistoryKind::Created | HistoryKind::Updated { .. } => ChangeKind::Group(g),
            HistoryKind::Deleted => ChangeKind::Deleted(g),
            HistoryKind::Restored => ChangeKind::Restored(g),
            HistoryKind::NestingLinked { .. }
            | HistoryKind::NestingModeChanged { .. }
            | HistoryKind::NestingRemoved { .. } => ChangeKind::Nesting {
                child: edge.child,
                parent: edge.parent,
            },
            HistoryKind::NestingRequested { .. } | HistoryKind::NestingAnswered { .. } => {
                ChangeKind::NestingRequest {
                    child: edge.child,
                    parent: edge.parent,
                }
            }
            HistoryKind::MemberAdded { .. }
            | HistoryKind::RoleChanged { .. }
            | HistoryKind::MemberRemoved { .. } => ChangeKind::Membership { group: g },
            HistoryKind::Invited { .. } | HistoryKind::InvitationClosed { .. } => {
                ChangeKind::Invitation { group: g }
            }
            HistoryKind::Granted { .. } | HistoryKind::GrantRevoked { .. } => {
                ChangeKind::Grant { group: g }
            }
        })
    }

    /// The other group of an edge entry (the one this entry is not the log of).
    #[must_use]
    pub fn other(&self) -> Option<ObjectId> {
        self.edge.map(|p| {
            if p.child == self.object {
                p.parent
            } else {
                p.child
            }
        })
    }
}

/// The entries of the rows `sql` selects (columns: id, the actor's three, at, object), in the order of the rows.
///
/// # Errors
/// `Storage`.
pub async fn read(c: &Tx<'_>, sql: &str, params: Vec<turso::Value>) -> Result<Vec<Logged>> {
    let mut out = Vec::new();
    for r in c.query(sql, params).await? {
        let id = get_text(&r, 0)?;
        let changes = log::changes_of(c.inner(), &id).await.map_err(adapt)?;
        let (kind, edge) = decode(&changes)?;
        out.push(Logged {
            object: get_id(&r, 5)?,
            entry: HistoryEntry {
                at: Utc::from_millis(get_int(&r, 4)?),
                actor: person_of(&r, 1)?,
                kind,
            },
            edge,
            id,
        });
    }
    Ok(out)
}
