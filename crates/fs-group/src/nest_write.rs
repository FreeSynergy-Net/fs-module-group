//! The small writes of the nesting tables: a new edge, a new request, a new mode, an answer, a removal.
//!
//! Pattern: Transaction script parts (each function is one write inside the caller's transaction, with the envelope of the object;
//! no rule is decided here, the callers ask the rule crate first).

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    Nesting, NestingMode, NestingRequest, NestingRequestKind, NestingSide, RequestState, Result,
};
use fs_objects::v5::envelope;

use crate::as2::{NESTING_REQUEST_TYPE, NESTING_TYPE};
use crate::codec::{adapt, id_value, int, text};
use crate::registry::{NESTING, NESTING_REQUEST};
use crate::rows_nesting::{approver, values as edge_values};
use crate::rows_request::values as request_values;
use crate::tx::Tx;
use crate::{edge_mode, pending};

/// The two groups of an edge or a request.
#[derive(Clone, Copy)]
pub struct Pair {
    pub child: ObjectId,
    pub parent: ObjectId,
}

/// Put a confirmed edge in: `linked_by` asked for it, `approved_by` agreed (empty when she managed both sides).
pub async fn edge(
    c: &Tx<'_>,
    now: i64,
    name: &str,
    pair: Pair,
    mode: NestingMode,
    linked_by: &PersonRef,
    approved_by: Option<PersonRef>,
) -> Result<Nesting> {
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, NESTING_TYPE, name, linked_by, now)
        .await
        .map_err(adapt)?;
    let e = Nesting {
        id,
        revision: Revision(1),
        child: pair.child,
        parent: pair.parent,
        mode,
        linked: Utc::from_millis(now),
        linked_by: linked_by.clone(),
        approved_by,
    };
    c.insert(&NESTING, edge_values(&e)?).await?;
    Ok(e)
}

/// Open a request to the side `asked`.
pub async fn request(
    c: &Tx<'_>,
    now: i64,
    name: &str,
    by: &PersonRef,
    pair: Pair,
    kind: NestingRequestKind,
    asked: NestingSide,
) -> Result<NestingRequest> {
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, NESTING_REQUEST_TYPE, name, by, now)
        .await
        .map_err(adapt)?;
    let q = NestingRequest {
        id,
        revision: Revision(1),
        child: pair.child,
        parent: pair.parent,
        kind,
        asked,
        state: RequestState::Pending,
        requested_by: by.clone(),
        requested: Utc::from_millis(now),
        answered_by: None,
        answered: None,
    };
    c.insert(&NESTING_REQUEST, request_values(&q)?).await?;
    Ok(q)
}

/// Set the mode of an edge (the rules said yes); the revision rises.
pub async fn mode(c: &Tx<'_>, now: i64, edge: &Nesting, to: NestingMode) -> Result<Nesting> {
    c.exec(
        "UPDATE group_nesting SET mode = ? WHERE id = ?",
        vec![text(edge_mode::of(to).word()), id_value(edge.id)],
    )
    .await?;
    let revision = envelope::bump(c.inner(), edge.id, edge.revision, None, now)
        .await
        .map_err(adapt)?;
    let mut e = edge.clone();
    e.mode = to;
    e.revision = revision;
    Ok(e)
}

/// End an edge (the row stays, `until` is set).
pub async fn end(c: &Tx<'_>, now: i64, edge: &Nesting) -> Result<()> {
    c.exec(
        "UPDATE group_nesting SET until = ? WHERE id = ?",
        vec![int(now), id_value(edge.id)],
    )
    .await?;
    envelope::bump(c.inner(), edge.id, edge.revision, None, now)
        .await
        .map_err(adapt)?;
    Ok(())
}

/// Close a request in `state`; `by` is set when somebody answered (not for a withdrawal).
pub async fn close(
    c: &Tx<'_>,
    now: i64,
    q: &NestingRequest,
    state: RequestState,
    by: Option<&PersonRef>,
) -> Result<NestingRequest> {
    let (aid, aart) = approver(by)?;
    let at = by.map_or_else(
        || crate::codec::opt_int(None),
        |_| crate::codec::opt_int(Some(now)),
    );
    c.exec(
        "UPDATE group_nesting_request SET state = ?, answered = ?, answered_by = ?, answered_by_art = ? WHERE id = ?",
        vec![text(pending::of(state).word()), at, aid, aart, id_value(q.id)],
    )
    .await?;
    let revision = envelope::bump(c.inner(), q.id, q.revision, None, now)
        .await
        .map_err(adapt)?;
    let mut done = q.clone();
    done.state = state;
    done.revision = revision;
    if let Some(p) = by {
        done.answered_by = Some(p.clone());
        done.answered = Some(Utc::from_millis(now));
    }
    Ok(done)
}

/// Withdraw every open request that matches `where_clause` (the pair of an edge that goes, a group that goes to the trash).
pub async fn withdraw_open(
    c: &Tx<'_>,
    now: i64,
    where_clause: &str,
    params: Vec<turso::Value>,
) -> Result<()> {
    let sql = format!(
        "SELECT id FROM group_nesting_request WHERE state = 'pending' AND ({where_clause})"
    );
    for r in c.query(&sql, params.clone()).await? {
        let id = crate::codec::get_id(&r, 0)?;
        c.exec(
            "UPDATE group_nesting_request SET state = ? WHERE id = ?",
            vec![
                text(pending::of(RequestState::Withdrawn).word()),
                id_value(id),
            ],
        )
        .await?;
        envelope::touch(c.inner(), id, None, now)
            .await
            .map_err(adapt)?;
    }
    Ok(())
}
