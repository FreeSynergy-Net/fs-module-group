//! The checks around a membership change: find the row, the owner guard, `LastManager`, `AlreadyThere`, the new number.
//!
//! Pattern: Specification (small checks over the rows of one group, each returning the contract's typed error; the
//! write functions in `ops_member` only call them in the order of the contract).

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef, Revision};
use fs_kernel_group_directory::groups::{
    Error, Field, FieldProblem, Level, Membership, Missing, ProblemKind, Result, Right, RoleRef,
    role_owner,
};

use crate::codec::{get_opt_int, get_opt_text, id_value, no_group, person_values};
use crate::rows::load;
use crate::rows_member::{LIVING, Row, SELECT, read};
use crate::standing;
use crate::tx::Tx;

/// The current membership `id` of a living group; an ended one, an unknown one and one of a trashed group are all `NotFound`.
pub async fn by_id(c: &Tx<'_>, id: ObjectId) -> Result<Row> {
    let sql = format!("{SELECT} WHERE m.id = ? AND {LIVING} AND m.until IS NULL");
    match c.query(&sql, vec![id_value(id)]).await?.first() {
        Some(r) => read(r),
        None => Err(Error::NotFound(Missing::Membership(id))),
    }
}

/// The name of a living group (the envelope name of its membership objects); `NotFound` for an unknown or trashed one.
pub async fn group_name(c: &Tx<'_>, group: ObjectId) -> Result<String> {
    match load(c, group).await? {
        Some(r) if r.deleted.is_none() => Ok(r.group.name),
        _ => Err(no_group(group)),
    }
}

/// Compare-and-set on the revision of a membership.
pub fn cas(m: &Membership, expected: Revision) -> Result<()> {
    cas_revision(m.revision, expected)
}

/// Compare-and-set on any revision: `Changed` with the current one when it is not the expected one.
pub fn cas_revision(current: Revision, expected: Revision) -> Result<()> {
    if current == expected {
        Ok(())
    } else {
        Err(Error::Changed { current })
    }
}

/// How many current memberships of `group` give `Manage`, and how many of them are owners.
pub async fn holders(c: &Tx<'_>, group: ObjectId) -> Result<(usize, usize)> {
    let mut manage = 0;
    let mut owners = 0;
    for r in c
        .query(
            "SELECT role FROM group_membership WHERE grp = ? AND until IS NULL",
            vec![id_value(group)],
        )
        .await?
    {
        let role = crate::roles::of_text(get_opt_text(&r, 0)?)?;
        if crate::roles::manages(role.as_ref()) {
            manage += 1;
        }
        if role.as_ref() == Some(&role_owner()) {
            owners += 1;
        }
    }
    Ok((manage, owners))
}

/// An owner membership is touched only by an owner, and never the last one (`LastManager`: the group would have no owner).
pub async fn guard_owner(c: &Tx<'_>, actor: &PersonRef, m: &Membership) -> Result<()> {
    if m.role.as_ref() != Some(&role_owner()) {
        return Ok(());
    }
    if standing::level(c, m.group, actor).await? < Level::Owner {
        return Err(Error::Forbidden {
            group: m.group,
            right: Right::Manage,
        });
    }
    if holders(c, m.group).await?.1 <= 1 {
        return Err(Error::LastManager);
    }
    Ok(())
}

/// Taking `Manage` away from `m` (leaving, or a role without it) must leave somebody who has it.
pub async fn keep_a_manager(c: &Tx<'_>, m: &Membership, new_role: Option<&RoleRef>) -> Result<()> {
    let by_grant = crate::grants::of_group(c, m.group)
        .await?
        .iter()
        .filter(|g| g.right == Right::Manage)
        .count();
    if crate::roles::manages(m.role.as_ref())
        && !crate::roles::manages(new_role)
        && holders(c, m.group).await?.0 + by_grant <= 1
    {
        return Err(Error::LastManager);
    }
    Ok(())
}

/// A group or an organisation is never a member (`WrongArt`), and a membership carries no frozen copy (`abzug`).
pub fn check_shape(p: &PersonRef) -> Result<()> {
    if matches!(p.art, PersonArt::Group | PersonArt::Organization) {
        return Err(Error::WrongArt {
            field: Field::Person,
            got: p.art,
        });
    }
    if p.abzug.is_some() {
        return Err(Error::Invalid(vec![FieldProblem {
            field: Field::Abzug,
            problem: ProblemKind::NoAbzug,
        }]));
    }
    Ok(())
}

/// The same person with the same role among the CURRENT members is `AlreadyThere` (the id of that row); former members
/// count in no rule.
pub async fn already_there(
    c: &Tx<'_>,
    group: ObjectId,
    person: &PersonRef,
    role: Option<&RoleRef>,
) -> Result<()> {
    let [pid, part, _] = person_values(person)?;
    let want = crate::roles::text_of(role);
    for r in c
        .query(
            "SELECT id, role FROM group_membership WHERE grp = ? AND person_id = ? AND person_art = ? AND until IS NULL",
            vec![id_value(group), pid, part],
        )
        .await?
    {
        if get_opt_text(&r, 1)? == want {
            return Err(Error::AlreadyThere(crate::codec::get_id(&r, 0)?));
        }
    }
    Ok(())
}

/// The id of a CURRENT membership of `person` in `group` (whatever its role), if she holds one. Called after `already_there` found no
/// membership with the wanted role, so a hit here is a membership with ANOTHER role.
pub async fn other_membership(
    c: &Tx<'_>,
    group: ObjectId,
    person: &PersonRef,
) -> Result<Option<ObjectId>> {
    let [pid, part, _] = person_values(person)?;
    let rows = c
        .query(
            "SELECT id FROM group_membership WHERE grp = ? AND person_id = ? AND person_art = ? AND until IS NULL ORDER BY sequence",
            vec![id_value(group), pid, part],
        )
        .await?;
    rows.first().map(|r| crate::codec::get_id(r, 0)).transpose()
}

/// The next number in the group (see `rows_member`): highest ever used plus one.
pub async fn next_sequence(c: &Tx<'_>, group: ObjectId) -> Result<i64> {
    let rows = c
        .query(
            "SELECT max(sequence) FROM group_membership WHERE grp = ?",
            vec![id_value(group)],
        )
        .await?;
    // `max` over no rows is NULL (the first row of a group is 1); a read error is passed on, never turned into 1.
    match rows.first() {
        Some(r) => Ok(get_opt_int(r, 0)?.unwrap_or(0) + 1),
        None => Ok(1),
    }
}
