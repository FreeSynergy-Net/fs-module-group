//! Edges: `request_nesting`, `change_nesting_mode`, `remove_nesting`, `nesting_effect`.
//!
//! Pattern: Transaction script (load, ask the rule crate, then write; compare-and-set on the revision). The rules of cycles,
//! depth and sensitive flow are the rule crate's, never decided here. Rights: `Manage` on one side makes a request to the other,
//! on both makes the edge at once; weakening to the mode that carries nothing and removing need one side. Who may do what with a
//! mode is asked of the mode object. Every write appends to the log of both groups (`history`). Not here: the mirror (own step of the module).

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{
    Error, HistoryKind, Missing, NestOutcome, Nesting, NestingEffect, NestingMode,
    NestingRequestKind, NestingSide, Result,
};

use crate::asker::Asker;
use crate::codec::id_value;
use crate::nest_error::contract;
use crate::nest_load::{Loaded, load};
use crate::nest_write::{self as write, Pair};
use crate::ops_member_check::cas_revision;
use crate::rows_nesting::{load as edge_by_id, of_pair};
use crate::rows_request::{open_for, stamp};
use crate::tx::Tx;
use crate::{edge_mode, history};

/// The two sides the asker manages: (child, parent).
async fn sides(
    c: &Tx<'_>,
    a: &Asker<'_>,
    child: ObjectId,
    parent: ObjectId,
) -> Result<(bool, bool)> {
    let (mc, mp) = (a.manages(c, child).await?, a.manages(c, parent).await?);
    if mc || mp {
        Ok((mc, mp))
    } else {
        Err(Error::Forbidden {
            group: child,
            right: fs_kernel_group_directory::groups::Right::Manage,
        })
    }
}

/// The side that must answer when the asker manages `mc` (the child) only or the parent only.
fn asked(mc: bool) -> NestingSide {
    if mc {
        NestingSide::AsParent
    } else {
        NestingSide::AsChild
    }
}

fn name_of(l: &Loaded, group: ObjectId) -> String {
    l.facts
        .get(&group)
        .map(|f| f.name.clone())
        .unwrap_or_default()
}

/// The edge `id` in force whose groups the asker may know of.
async fn known_edge(c: &Tx<'_>, a: &Asker<'_>, l: &Loaded, id: ObjectId) -> Result<Nesting> {
    let missing = || Error::NotFound(Missing::Nesting(id));
    let e = edge_by_id(c, id).await?.ok_or_else(missing)?;
    a.visible(l, e.child).map_err(|_| missing())?;
    a.visible(l, e.parent).map_err(|_| missing())?;
    Ok(e)
}

/// Ask for an edge `child` belongs to `parent`.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `AlreadyThere`, `Cycle`, `TooDeep`, `ModeConflict`.
pub async fn request(
    c: Tx<'_>,
    a: &Asker<'_>,
    child: ObjectId,
    parent: ObjectId,
    mode: NestingMode,
) -> Result<NestOutcome> {
    let r = request_in(&c, a, child, parent, mode).await;
    c.finish(r).await
}

async fn request_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    child: ObjectId,
    parent: ObjectId,
    mode: NestingMode,
) -> Result<NestOutcome> {
    let mut l = load(c, a.limit(), false).await?;
    a.visible(&l, child)?;
    a.visible(&l, parent)?;
    let (mc, mp) = sides(c, a, child, parent).await?;
    if let Some(e) = of_pair(c, child, parent).await? {
        return Err(Error::AlreadyThere(e.id));
    }
    if let Some(r) = open_for(c, child, parent, None).await? {
        return Err(Error::AlreadyThere(r));
    }
    l.tree
        .link(&child, &parent, edge_mode::of(mode).rule())
        .map_err(contract)?;
    let name = name_of(&l, child);
    if mc && mp {
        let e = write::edge(
            c,
            a.now(),
            &name,
            Pair { child, parent },
            mode,
            a.actor(),
            None,
        )
        .await?;
        history::append_edge(c, Pair { child, parent }, a.actor(), a.now(), |other| {
            HistoryKind::NestingLinked { other, mode }
        })
        .await?;
        return Ok(NestOutcome::Linked(e));
    }
    let q = write::request(
        c,
        a.now(),
        &name,
        a.actor(),
        Pair { child, parent },
        NestingRequestKind::Link { mode },
        asked(mc),
    )
    .await?;
    history::append_edge(c, Pair { child, parent }, a.actor(), a.now(), |other| {
        HistoryKind::NestingRequested { other, mode }
    })
    .await?;
    Ok(NestOutcome::Requested(q))
}

/// Change the mode of an edge.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `Changed`, `AlreadyThere`, `Cycle`, `TooDeep`, `ModeConflict`.
pub async fn change_mode(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    mode: NestingMode,
) -> Result<NestOutcome> {
    let r = change_mode_in(&c, a, id, expected, mode).await;
    c.finish(r).await
}

async fn change_mode_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    mode: NestingMode,
) -> Result<NestOutcome> {
    let mut loaded = load(c, a.limit(), false).await?;
    let edge = known_edge(c, a, &loaded, id).await?;
    let (mc, mp) = sides(c, a, edge.child, edge.parent).await?;
    cas_revision(edge.revision, expected)?;
    if edge.mode == mode {
        return Err(Error::AlreadyThere(id));
    }
    if let Some(r) = open_for(c, edge.child, edge.parent, Some(id)).await? {
        return Err(Error::AlreadyThere(r));
    }
    let to = edge_mode::of(mode);
    loaded
        .tree
        .change_mode(&edge.child, &edge.parent, to.rule())
        .map_err(contract)?;
    let pair = Pair {
        child: edge.child,
        parent: edge.parent,
    };
    if !to.needs_both_sides() || (mc && mp) {
        let done = write::mode(c, a.now(), &edge, mode).await?;
        history::append_edge(c, pair, a.actor(), a.now(), |other| {
            HistoryKind::NestingModeChanged {
                other,
                from: edge.mode,
                to: mode,
            }
        })
        .await?;
        return Ok(NestOutcome::Linked(done));
    }
    let kind = NestingRequestKind::ChangeMode {
        nesting: id,
        from: edge.mode,
        to: mode,
    };
    let name = name_of(&loaded, edge.child);
    let q = write::request(
        c,
        a.now(),
        &name,
        a.actor(),
        Pair {
            child: edge.child,
            parent: edge.parent,
        },
        kind,
        asked(mc),
    )
    .await?;
    stamp(c, q.id, edge.revision).await?;
    history::append_edge(c, pair, a.actor(), a.now(), |other| {
        HistoryKind::NestingRequested { other, mode }
    })
    .await?;
    Ok(NestOutcome::Requested(q))
}

/// Dissolve an edge (one side's `Manage` is enough); its open requests are withdrawn.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `Changed`.
pub async fn remove(c: Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let r = remove_in(&c, a, id, expected).await;
    c.finish(r).await
}

async fn remove_in(c: &Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let l = load(c, a.limit(), false).await?;
    let e = known_edge(c, a, &l, id).await?;
    sides(c, a, e.child, e.parent).await?;
    cas_revision(e.revision, expected)?;
    write::end(c, a.now(), &e).await?;
    write::withdraw_open(
        c,
        a.now(),
        "child = ? AND parent = ?",
        vec![id_value(e.child), id_value(e.parent)],
    )
    .await?;
    let pair = Pair {
        child: e.child,
        parent: e.parent,
    };
    history::append_edge(c, pair, a.actor(), a.now(), |other| {
        HistoryKind::NestingRemoved { other }
    })
    .await
}

/// What the edge (or a change of its mode) would do, without writing.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `AlreadyThere`, `Cycle`, `TooDeep`, `ModeConflict`.
pub async fn effect(
    tx: &Tx<'_>,
    asker: &Asker<'_>,
    child: ObjectId,
    parent: ObjectId,
    mode: NestingMode,
) -> Result<NestingEffect> {
    let loaded = load(tx, asker.limit(), true).await?;
    asker.visible(&loaded, child)?;
    asker.visible(&loaded, parent)?;
    sides(tx, asker, child, parent).await?;
    if let Some(edge) = of_pair(tx, child, parent)
        .await?
        .filter(|edge| edge.mode == mode)
    {
        return Err(Error::AlreadyThere(edge.id));
    }
    let number = loaded
        .tree
        .nesting_effect(&child, &parent, edge_mode::of(mode).rule())
        .map_err(contract)?;
    Ok(NestingEffect {
        mode,
        groups_affected: number.groups_affected,
        persons_gained: number.persons_gained,
        persons_lost: number.persons_lost,
    })
}
