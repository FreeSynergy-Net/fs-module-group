//! A nesting request as a row: the columns to select, the row to the contract's `NestingRequest`, the values of a new row.
//!
//! Pattern: Data Mapper (one place knows the column order of `group_nesting_request`). The state word is read through the state
//! objects of `pending`, the mode words through the mode objects of `edge_mode`.

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{
    Error, NestingRequest, NestingRequestKind, NestingSide, Result, StorageKind,
};
use turso::Value;

use crate::codec::{
    get_id, get_int, get_opt_int, get_opt_text, get_text, get_utc, id_value, int, opt_int,
    person_of, person_values, text,
};
use crate::rows_nesting::approver;
use crate::{edge_mode, pending};

/// The columns in the order `read` expects; the empty columns complete `person_of`.
pub const SELECT: &str = "SELECT r.id, r.child, r.parent, r.kind, r.mode, r.from_mode, r.nesting, r.asked, r.state, \
    r.requested, r.requested_by, r.requested_by_art, NULL, r.answered, r.answered_by, r.answered_by_art, NULL, o.rev \
    FROM group_nesting_request r JOIN objects o ON o.id = r.id \
    JOIN objects oc ON oc.id = r.child JOIN objects op ON op.id = r.parent";

/// Only requests of groups that are out of the trash.
pub const LIVING: &str = "oc.deleted IS NULL AND op.deleted IS NULL";

const KIND_LINK: &str = "link";
const KIND_CHANGE: &str = "change_mode";

/// The stored word of a side.
#[must_use]
pub fn side_word(side: NestingSide) -> &'static str {
    match side {
        NestingSide::AsChild => "child",
        NestingSide::AsParent => "parent",
    }
}

fn side_of(word: &str) -> Result<NestingSide> {
    match word {
        "child" => Ok(NestingSide::AsChild),
        "parent" => Ok(NestingSide::AsParent),
        _ => Err(Error::Storage(StorageKind::Corrupt)),
    }
}

/// Read one row of [`SELECT`].
///
/// # Errors
/// `Storage(Corrupt)` for a row that does not read back.
pub fn read(r: &crate::codec::Row) -> Result<NestingRequest> {
    let to = edge_mode::of_word(&get_text(r, 4)?)?.contract();
    let kind = if get_text(r, 3)? == KIND_LINK {
        NestingRequestKind::Link { mode: to }
    } else {
        let from = get_opt_text(r, 5)?.ok_or(Error::Storage(StorageKind::Corrupt))?;
        NestingRequestKind::ChangeMode {
            nesting: get_id(r, 6)?,
            from: edge_mode::of_word(&from)?.contract(),
            to,
        }
    };
    let answered_by = match get_opt_text(r, 14)? {
        Some(_) => Some(person_of(r, 14)?),
        None => None,
    };
    Ok(NestingRequest {
        id: get_id(r, 0)?,
        revision: Revision(u64::try_from(get_int(r, 17)?).unwrap_or(0)),
        child: get_id(r, 1)?,
        parent: get_id(r, 2)?,
        kind,
        asked: side_of(&get_text(r, 7)?)?,
        state: pending::of_word(&get_text(r, 8)?)?.state(),
        requested_by: person_of(r, 10)?,
        requested: get_utc(r, 9)?,
        answered_by,
        answered: get_opt_int(r, 13)?
            .map(fs_kernel_group_directory::groups::shared::Utc::from_millis),
    })
}

/// The values of a new request in the column order of `group_nesting_request`.
pub fn values(q: &NestingRequest) -> Result<Vec<Value>> {
    let (kind, to, from, nesting) = match &q.kind {
        NestingRequestKind::Link { mode } => (
            KIND_LINK,
            *mode,
            crate::codec::opt_text(None),
            crate::codec::opt_text(None),
        ),
        NestingRequestKind::ChangeMode { nesting, from, to } => (
            KIND_CHANGE,
            *to,
            text(edge_mode::of(*from).word()),
            id_value(*nesting),
        ),
    };
    let [rid, rart, _] = person_values(&q.requested_by)?;
    let (aid, aart) = approver(q.answered_by.as_ref())?;
    Ok(vec![
        id_value(q.id),
        id_value(q.child),
        id_value(q.parent),
        text(kind),
        text(edge_mode::of(to).word()),
        from,
        nesting,
        text(side_word(q.asked)),
        text(pending::of(q.state).word()),
        int(q.requested.millis()),
        rid,
        rart,
        opt_int(q.answered.map(|u| u.millis())),
        aid,
        aart,
        opt_int(None),
    ])
}

/// The revision the edge had when a mode change was asked (set by [`stamp`], `None` for a link).
///
/// # Errors
/// `Storage`.
pub async fn stamped(c: &crate::tx::Tx<'_>, id: ObjectId) -> Result<Option<Revision>> {
    let rows = c
        .query(
            "SELECT edge_revision FROM group_nesting_request WHERE id = ?",
            vec![id_value(id)],
        )
        .await?;
    match rows.first() {
        Some(r) => Ok(get_opt_int(r, 0)?.map(|n| Revision(u64::try_from(n).unwrap_or(0)))),
        None => Ok(None),
    }
}

/// Remember the revision the edge has now, so that approving notices ANY later change of the edge (also a flip and back).
///
/// # Errors
/// `Storage`.
pub async fn stamp(c: &crate::tx::Tx<'_>, id: ObjectId, edge: Revision) -> Result<()> {
    c.exec(
        "UPDATE group_nesting_request SET edge_revision = ? WHERE id = ?",
        vec![
            int(i64::try_from(edge.number()).unwrap_or(i64::MAX)),
            id_value(id),
        ],
    )
    .await?;
    Ok(())
}

/// A request by id, whatever its state; `None` when there is none (or a group of it is in the trash).
///
/// # Errors
/// `Storage`.
pub async fn load(c: &crate::tx::Tx<'_>, id: ObjectId) -> Result<Option<NestingRequest>> {
    let sql = format!("{SELECT} WHERE r.id = ? AND {LIVING}");
    c.query(&sql, vec![id_value(id)])
        .await?
        .first()
        .map(read)
        .transpose()
}

/// The open request for a pair (a link) or for an edge (a mode change); its id.
///
/// # Errors
/// `Storage`.
pub async fn open_for(
    c: &crate::tx::Tx<'_>,
    child: ObjectId,
    parent: ObjectId,
    edge: Option<ObjectId>,
) -> Result<Option<ObjectId>> {
    let (sql, mut params) = match edge {
        None => (
            "SELECT id FROM group_nesting_request WHERE child = ? AND parent = ? AND state = 'pending' AND kind = 'link'",
            vec![id_value(child), id_value(parent)],
        ),
        Some(e) => (
            "SELECT id FROM group_nesting_request WHERE nesting = ? AND state = 'pending'",
            vec![id_value(e)],
        ),
    };
    let rows = c.query(sql, std::mem::take(&mut params)).await?;
    rows.first().map(|r| get_id(r, 0)).transpose()
}
