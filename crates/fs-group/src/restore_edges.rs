//! The edges of a group that comes back from the trash: each is checked again, and one that would close a cycle (or break the
//! sensitive rule) in the meantime stays away.
//!
//! Pattern: Specification over the rule crate (the tree is loaded with the group alive; its own edges are taken out and put back
//! one by one in the order they were made, the rule crate says yes or no; a no ends the edge, withdraws the requests of its pair
//! and writes `NestingRemoved` to the log of both groups). Nothing is decided here that the rule crate decides.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{HistoryKind, Nesting, Result};
use fs_lib_group_nesting::DepthLimit;

use crate::codec::id_value;
use crate::nest_load::load;
use crate::nest_write::{self as write, Pair};
use crate::tx::Tx;
use crate::{edge_mode, history};

/// Check the edges of `group` after `restore`.
///
/// # Errors
/// `Storage`.
pub async fn recheck(
    c: &Tx<'_>,
    limit: DepthLimit,
    actor: &PersonRef,
    now: i64,
    group: ObjectId,
) -> Result<()> {
    let mut l = load(c, limit, false).await?;
    let mine: Vec<Nesting> = l
        .edges
        .iter()
        .filter(|e| e.child == group || e.parent == group)
        .cloned()
        .collect();
    for e in &mine {
        let _ = l.tree.unlink(&e.child, &e.parent);
    }
    for e in mine {
        if l.tree
            .link(&e.child, &e.parent, edge_mode::of(e.mode).rule())
            .is_ok()
        {
            continue;
        }
        write::end(c, now, &e).await?;
        write::withdraw_open(
            c,
            now,
            "child = ? AND parent = ?",
            vec![id_value(e.child), id_value(e.parent)],
        )
        .await?;
        let pair = Pair {
            child: e.child,
            parent: e.parent,
        };
        history::append_edge(c, pair, actor, now, |other| HistoryKind::NestingRemoved {
            other,
        })
        .await?;
    }
    Ok(())
}
