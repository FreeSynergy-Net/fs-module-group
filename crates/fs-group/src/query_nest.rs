//! Reading the nesting: the edges of a group, the ancestors and the descendants.
//!
//! Pattern: Query object (the rows are loaded once; the walk is a plain breadth-first search over the edges of the tree, every
//! group once, never the asked one, and it ends on a cycle that only `Single` edges close). What the asker may not read is
//! left out, also on the way; the effective members and their cycle/depth rules are the rule crate's.

use std::collections::{BTreeSet, VecDeque};

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{Nesting, NestingSide, Result};

use crate::asker::Asker;
use crate::nest_load::{Loaded, load};
use crate::tx::Tx;

/// The edges of `group` on one side; an edge to a group the asker may not know is left out.
///
/// # Errors
/// `NotFound`.
pub async fn nestings(
    c: &Tx<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    side: NestingSide,
) -> Result<Vec<Nesting>> {
    let l = load(c, a.limit(), false).await?;
    a.visible(&l, group)?;
    Ok(l.edges
        .iter()
        .filter(|e| match side {
            NestingSide::AsChild => e.child == group && a.visible(&l, e.parent).is_ok(),
            NestingSide::AsParent => e.parent == group && a.visible(&l, e.child).is_ok(),
        })
        .cloned()
        .collect())
}

/// All groups above (`up`) or below `start`, every mode, each once.
///
/// # Errors
/// `NotFound`.
pub async fn reach(c: &Tx<'_>, a: &Asker<'_>, start: ObjectId, up: bool) -> Result<Vec<ObjectId>> {
    let l = load(c, a.limit(), false).await?;
    a.visible(&l, start)?;
    let readable = a.readable_set(c, &l, l.facts.keys().copied()).await?;
    Ok(walk(&l, start, up, &|g| {
        readable.get(&g).copied().unwrap_or(false)
    }))
}

fn walk(l: &Loaded, start: ObjectId, up: bool, pass: &dyn Fn(ObjectId) -> bool) -> Vec<ObjectId> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let mut queue = VecDeque::from([start]);
    while let Some(at) = queue.pop_front() {
        for e in &l.edges {
            let (from, to) = if up {
                (e.child, e.parent)
            } else {
                (e.parent, e.child)
            };
            if from == at && to != start && pass(to) && seen.insert(to) {
                out.push(to);
                queue.push_back(to);
            }
        }
    }
    out
}
