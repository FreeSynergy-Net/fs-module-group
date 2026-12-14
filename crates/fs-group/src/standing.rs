//! What the asking person is in a group: her level (from her current memberships) and what that lets her do.
//!
//! Pattern: Specification (small rules over the memberships). The level is exactly the roles of her own current memberships:
//! `owner` and `manager` hold `Manage`, `member` and no role only belong. What she may DO also counts grants (`holding`).

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{
    Error, Level, Result, Right, RoleRef, Visibility, role_owner,
};

use crate::codec::{get_id, get_opt_text, id_value, person_values};
use crate::roles;
use crate::tx::Tx;

/// The roles of the current memberships `who` has in `group` (none = not a member).
pub async fn roles_of(
    c: &Tx<'_>,
    group: ObjectId,
    who: &PersonRef,
) -> Result<Vec<Option<RoleRef>>> {
    let [pid, part, _] = person_values(who)?;
    c.query(
        "SELECT role FROM group_membership WHERE grp = ? AND person_id = ? AND person_art = ? AND until IS NULL",
        vec![id_value(group), pid, part],
    )
    .await?
    .iter()
    .map(|r| roles::of_text(get_opt_text(r, 0)?))
    .collect()
}

/// The id of the current membership that gives `who` `Manage` in `group` (owner or manager), if any.
pub async fn managing_membership(
    c: &Tx<'_>,
    group: ObjectId,
    who: &PersonRef,
) -> Result<Option<ObjectId>> {
    let [pid, part, _] = person_values(who)?;
    for r in c
        .query(
            "SELECT id, role FROM group_membership WHERE grp = ? AND person_id = ? AND person_art = ? AND until IS NULL ORDER BY sequence",
            vec![id_value(group), pid, part],
        )
        .await?
    {
        if roles::manages(roles::of_text(get_opt_text(&r, 1)?)?.as_ref()) {
            return Ok(Some(get_id(&r, 0)?));
        }
    }
    Ok(None)
}

/// The level of `who` in `group`.
pub async fn level(c: &Tx<'_>, group: ObjectId, who: &PersonRef) -> Result<Level> {
    let held = roles_of(c, group, who).await?;
    Ok(if held.iter().flatten().any(|r| *r == role_owner()) {
        Level::Owner
    } else if held.iter().any(|r| roles::manages(r.as_ref())) {
        Level::Manager
    } else if held.is_empty() {
        Level::None
    } else {
        Level::Member
    })
}

/// `Ok` when `who` holds `right` in `group` (by a role, a grant, or a grant of a group she belongs to); else `Forbidden`.
///
/// # Errors
/// `Forbidden { group, right }`.
pub async fn need(c: &Tx<'_>, group: ObjectId, who: &PersonRef, right: Right) -> Result<()> {
    if crate::holding::decide(c, group, who, right).await?.allowed {
        Ok(())
    } else {
        Err(Error::Forbidden { group, right })
    }
}

/// Whether `who` may read the member list of a group with this `visibility`; a `sensitive` group is never open to
/// everyone, only to its members (the rule of the contract).
pub async fn may_see(
    c: &Tx<'_>,
    group: ObjectId,
    visibility: Visibility,
    sensitive: bool,
    who: &PersonRef,
) -> Result<bool> {
    let at = match (visibility, sensitive) {
        (Visibility::Everyone, false) => return Ok(true),
        (Visibility::Members, _) | (Visibility::Everyone, true) => Level::Member,
        (Visibility::Managers, _) => Level::Manager,
    };
    Ok(level(c, group, who).await? >= at)
}

/// `Ok` when `who` may read the member list, else `Forbidden(Read)`.
///
/// # Errors
/// `Forbidden { right: Read }`.
pub async fn see_members(
    c: &Tx<'_>,
    group: ObjectId,
    visibility: Visibility,
    sensitive: bool,
    who: &PersonRef,
) -> Result<()> {
    if may_see(c, group, visibility, sensitive, who).await? {
        Ok(())
    } else {
        Err(Error::Forbidden {
            group,
            right: Right::Read,
        })
    }
}
