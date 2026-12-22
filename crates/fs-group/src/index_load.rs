//! Builds the snapshot of `GroupIndex` from the store (the one async reader of the index).
//!
//! Pattern: Builder (reads the rows in force once, in one read, and hands plain facts to the pure index; nothing is decided here).
//! The stamp is a fingerprint of the objects table (count, sum of revisions, highest revision): the writer replaces the snapshot itself in
//! the same step as its own write, so the stamp only has to notice a writer nobody expected (a changed fingerprint makes the index cold).

#![allow(dead_code)] // wired by `GroupRights` (checklist card "Rights check cost")

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{Result, RoleBook};
use fs_lib_group_nesting::DepthLimit;

use crate::codec::{get_id, get_int, get_opt_text, person_of};
use crate::grants;
use crate::index::{GrantFact, GroupFact, Held, Snapshot};
use crate::nest_load::{WhoKey, load};
use crate::roles;
use crate::tx::Tx;

/// The fingerprint of the store as the index was built at it.
///
/// # Errors
/// `Storage`.
pub(crate) async fn stamp(c: &Tx<'_>) -> Result<u64> {
    let rows = c
        .query(
            "SELECT COUNT(*), COALESCE(SUM(rev), 0), COALESCE(MAX(rev), 0) FROM objects",
            vec![],
        )
        .await?;
    let Some(r) = rows.first() else {
        return Ok(0);
    };
    let (n, sum, max) = (get_int(r, 0)?, get_int(r, 1)?, get_int(r, 2)?);
    Ok(u64::try_from(n).unwrap_or(0).rotate_left(40)
        ^ u64::try_from(sum).unwrap_or(0).rotate_left(16)
        ^ u64::try_from(max).unwrap_or(0))
}

/// The snapshot of the store as of `revision` (read the stamp FIRST, in the same read).
///
/// # Errors
/// `Storage`; `Unavailable(People)` when the role book cannot say which roles are admin roles.
pub(crate) async fn snapshot(
    c: &Tx<'_>,
    revision: u64,
    limit: DepthLimit,
    book: &dyn RoleBook,
) -> Result<Snapshot> {
    let loaded = load(c, limit, true).await?;
    let groups: BTreeMap<ObjectId, GroupFact> = loaded
        .facts
        .iter()
        .filter(|(_, f)| f.living)
        .map(|(id, f)| {
            (
                *id,
                GroupFact {
                    sensitive: f.sensitive,
                },
            )
        })
        .collect();
    let mut held = Vec::new();
    for r in c
        .query(
            "SELECT grp, person_id, person_art, NULL, role FROM group_membership WHERE until IS NULL",
            vec![],
        )
        .await?
    {
        let role_text = get_opt_text(&r, 4)?;
        let manages = roles::manages(roles::of_text(role_text.clone())?.as_ref());
        held.push(Held {
            group: get_id(&r, 0)?,
            who: WhoKey::of(&person_of(&r, 1)?),
            role: role_text,
            manages,
        });
    }
    let mut grant_facts = Vec::new();
    for g in c
        .query(&format!("{} WHERE x.until IS NULL", grants::SELECT), vec![])
        .await?
        .iter()
        .map(grants::read)
    {
        let g = g?;
        let holder_group = (g.holder.art
            == fs_kernel_group_directory::groups::shared::PersonArt::Group)
            .then(|| fs_kernel_group_directory::id_of_reference(&g.holder.id))
            .flatten();
        grant_facts.push(GrantFact {
            group: g.group,
            right: g.right,
            person: holder_group.is_none().then(|| WhoKey::of(&g.holder)),
            holder_group,
        });
    }
    Ok(Snapshot {
        revision,
        groups,
        held,
        grants: grant_facts,
        admin_roles: roles::admin_texts(book).await?,
        tree: loaded.tree,
    })
}
