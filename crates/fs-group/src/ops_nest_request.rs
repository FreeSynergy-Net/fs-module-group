//! Requests between groups: `nesting_requests`, `answer_nesting_request`, `withdraw_nesting_request`.
//!
//! Pattern: State (the request is open until it is answered or withdrawn; the states are the objects of `pending`) + Transaction
//! script. Approving asks the rule crate again, as for a new edge, and answers `Changed` when the edge moved since the request.
//! An AI never answers (it holds no `Manage`) and does not see a request of a sensitive group (`NotFound`).

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{
    Error, HistoryKind, Missing, NestingRequest, NestingRequestKind, NestingSide, RequestAnswer,
    RequestSide, RequestState, Result, Right,
};

use crate::asker::Asker;
use crate::nest_error::contract;
use crate::nest_load::{Loaded, load};
use crate::nest_write::{self as write, Pair};
use crate::ops_member_check::cas_revision;
use crate::rows_nesting::{load as edge_by_id, of_pair};
use crate::rows_request::{SELECT, load as request_by_id, read, stamped};
use crate::tx::Tx;
use crate::{edge_mode, history, pending};

/// The requests the group takes part in, oldest first (`Manage` of the group needed).
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`.
pub async fn list(
    c: &Tx<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    side: RequestSide,
) -> Result<Vec<NestingRequest>> {
    let l = load(c, a.limit(), false).await?;
    a.visible(&l, group)?;
    a.need_manage(c, group).await?;
    // Requests of a group that went to the trash stay listed (as withdrawn); only a request that names a hidden group is left out.
    let sql = format!("{SELECT} WHERE (r.child = ? OR r.parent = ?) ORDER BY r.requested, r.id");
    let mut out = Vec::new();
    for row in c
        .query(
            &sql,
            vec![crate::codec::id_value(group), crate::codec::id_value(group)],
        )
        .await?
    {
        let q = read(&row)?;
        let asked_here = (q.asked == NestingSide::AsChild) == (q.child == group);
        if asked_here == (side == RequestSide::Incoming) && !a.hides(q.child) && !a.hides(q.parent)
        {
            out.push(q);
        }
    }
    Ok(out)
}

/// The request `id` whose groups the asker may know of.
async fn known(c: &Tx<'_>, a: &Asker<'_>, l: &Loaded, id: ObjectId) -> Result<NestingRequest> {
    let missing = || Error::NotFound(Missing::NestingRequest(id));
    let q = request_by_id(c, id).await?.ok_or_else(missing)?;
    a.visible(l, q.child).map_err(|_| missing())?;
    a.visible(l, q.parent).map_err(|_| missing())?;
    Ok(q)
}

/// The group of the side a request asks.
fn asked_group(q: &NestingRequest) -> ObjectId {
    match q.asked {
        NestingSide::AsChild => q.child,
        NestingSide::AsParent => q.parent,
    }
}

/// The group of the side that asked (the requester managed it when she sent the request).
fn asking_group(q: &NestingRequest) -> ObjectId {
    match q.asked {
        NestingSide::AsChild => q.parent,
        NestingSide::AsParent => q.child,
    }
}

/// Answer a request: the manager of the asked side.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `Changed`, `RequestClosed`, and the errors of a new edge or a mode change.
pub async fn answer(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    answer: RequestAnswer,
) -> Result<NestingRequest> {
    let r = answer_in(&c, a, id, expected, answer).await;
    c.finish_kept(r).await
}

async fn answer_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    answer: RequestAnswer,
) -> Result<Result<NestingRequest>> {
    let mut l = load(c, a.limit(), false).await?;
    let q = known(c, a, &l, id).await?;
    a.need_manage(c, asked_group(&q)).await?;
    cas_revision(q.revision, expected)?;
    pending::of(q.state).ensure_open()?;
    let pair = Pair {
        child: q.child,
        parent: q.parent,
    };
    if answer == RequestAnswer::Decline {
        let done = write::close(c, a.now(), &q, RequestState::Declined, Some(a.actor())).await?;
        return answered(c, a, pair, done).await.map(Ok);
    }
    // Approving makes the edge both sides' consent: the requester must STILL be a human who manages the side that asked (declining
    // needs nothing of her). Read in THIS transaction, the one that writes the edge. If not, the request is closed as withdrawn (stored
    // and logged, committed) and the answer says it is closed.
    let asking = asking_group(&q);
    if !a
        .sender_still(c, &q.requested_by, asking, Right::Manage)
        .await?
    {
        let done = write::close(c, a.now(), &q, RequestState::Withdrawn, None).await?;
        answered(c, a, pair, done).await?;
        return Ok(Err(Error::RequestClosed(RequestState::Withdrawn)));
    }
    let name = l
        .facts
        .get(&q.child)
        .map(|f| f.name.clone())
        .unwrap_or_default();
    match q.kind {
        NestingRequestKind::Link { mode } => {
            if let Some(e) = of_pair(c, q.child, q.parent).await? {
                return Err(Error::AlreadyThere(e.id));
            }
            l.tree
                .link(&q.child, &q.parent, edge_mode::of(mode).rule())
                .map_err(contract)?;
            write::edge(
                c,
                a.now(),
                &name,
                Pair {
                    child: q.child,
                    parent: q.parent,
                },
                mode,
                &q.requested_by,
                Some(a.actor().clone()),
            )
            .await?;
            history::append_edge(c, pair, a.actor(), a.now(), |other| {
                HistoryKind::NestingLinked { other, mode }
            })
            .await?;
        }
        NestingRequestKind::ChangeMode { nesting, to, .. } => {
            // The edge is gone or has been written since the request (a mode, a move, a removal, also a flip and back): `Changed`.
            let Some(edge) = edge_by_id(c, nesting).await? else {
                return Err(Error::Changed {
                    current: q.revision,
                });
            };
            if stamped(c, q.id).await? != Some(edge.revision) {
                return Err(Error::Changed {
                    current: edge.revision,
                });
            }
            l.tree
                .change_mode(&q.child, &q.parent, edge_mode::of(to).rule())
                .map_err(contract)?;
            write::mode(c, a.now(), &edge, to).await?;
            history::append_edge(c, pair, a.actor(), a.now(), |other| {
                HistoryKind::NestingModeChanged {
                    other,
                    from: edge.mode,
                    to,
                }
            })
            .await?;
        }
    }
    let done = write::close(c, a.now(), &q, RequestState::Approved, Some(a.actor())).await?;
    answered(c, a, pair, done).await.map(Ok)
}

/// Write the answer (or the withdrawal) of a request to the log of both groups.
async fn answered(
    c: &Tx<'_>,
    a: &Asker<'_>,
    pair: Pair,
    done: NestingRequest,
) -> Result<NestingRequest> {
    history::append_edge(c, pair, a.actor(), a.now(), |other| {
        HistoryKind::NestingAnswered {
            other,
            state: done.state,
        }
    })
    .await?;
    Ok(done)
}

/// Withdraw a request: who asked, or a manager of the asking side.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `Changed`, `RequestClosed`.
pub async fn withdraw(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
) -> Result<NestingRequest> {
    let r = withdraw_in(&c, a, id, expected).await;
    c.finish(r).await
}

async fn withdraw_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
) -> Result<NestingRequest> {
    let l = load(c, a.limit(), false).await?;
    let q = known(c, a, &l, id).await?;
    let asking = asking_group(&q);
    if q.requested_by != *a.actor() && !a.manages(c, asking).await? {
        return Err(Error::Forbidden {
            group: asking,
            right: Right::Manage,
        });
    }
    cas_revision(q.revision, expected)?;
    pending::of(q.state).ensure_open()?;
    let pair = Pair {
        child: q.child,
        parent: q.parent,
    };
    let done = write::close(c, a.now(), &q, RequestState::Withdrawn, None).await?;
    answered(c, a, pair, done).await
}
