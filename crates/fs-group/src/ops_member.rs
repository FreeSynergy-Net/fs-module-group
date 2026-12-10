//! Joining, changing the role and leaving: one transaction each over the envelope and the membership row.
//!
//! Pattern: Transaction script (check in the order of the contract, then write; compare-and-set on the revision of the
//! membership's envelope). Leaving keeps the row and sets `until`; joining again is a new row. Stage 1 limits, said once:
//! rights are the levels of the asker's own memberships (`standing`), no grants, no nesting; the AI rules need the people
//! port's `PersonFacts` and are not enforced yet (a card), the person must be known to the `PersonDirectory` port.

use fs_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_group_directory::groups::{
    Error, HistoryKind, Membership, Missing, PersonDirectory, PersonFacts, Result, Right, RoleRef,
    Unreachable,
};
use fs_objects::v5::envelope;

use crate::as2::MEMBERSHIP_TYPE;
use crate::codec::{adapt, id_value, int};
use crate::history;
use crate::ops_member_check::{
    already_there, by_id, cas, check_shape, group_name, guard_owner, keep_a_manager, next_sequence,
};
use crate::registry::MEMBERSHIP;
use crate::roles::{Grant, grantable};
use crate::rows_member::values;
use crate::standing::need;
use crate::tx::Tx;

/// The ports `add` asks: the people (names; optional) and the facts (who is a human; always there).
pub struct Ports<'a> {
    pub people: Option<&'a dyn PersonDirectory>,
    pub facts: &'a dyn PersonFacts,
}

/// Add `person` to `group` with `role` (none, `member`, `manager`).
///
/// # Errors
/// `NotFound` (group, or the person for the port), `Forbidden`, `WrongArt`, `Invalid` (role, abzug), `AlreadyThere`,
/// `Unavailable(People)` when no port is set.
pub async fn add(
    c: Tx<'_>,
    ports: &Ports<'_>,
    actor: &PersonRef,
    now: i64,
    group: ObjectId,
    person: &PersonRef,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let r = add_in(&c, ports, actor, now, group, person, role).await;
    c.finish(r).await
}

async fn add_in(
    c: &Tx<'_>,
    ports: &Ports<'_>,
    actor: &PersonRef,
    now: i64,
    group: ObjectId,
    person: &PersonRef,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let name = group_name(c, group).await?;
    need(c, group, actor, Right::AddMembers).await?;
    if grantable(role)? == Grant::Never {
        return Err(Error::Forbidden {
            group,
            right: Right::Manage,
        });
    }
    check_shape(person)?;
    let Some(book) = ports.people else {
        return Err(Error::Unavailable(Unreachable::People));
    };
    if book.display(person).await?.is_none() {
        return Err(Error::NotFound(Missing::Person(person.id.clone())));
    }
    // Only a person the facts port names as a human joins: an AI never, an unknown status or a failing port: refused, not labelled.
    match ports.facts.is_agent(person).await {
        Ok(Some(false)) => {}
        Ok(Some(true)) => return Err(Error::AiNotMember { group }),
        _ => return Err(Error::AiStatusUnknown),
    }
    already_there(c, group, person, role).await?;
    let sequence = next_sequence(c, group).await?;
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, MEMBERSHIP_TYPE, &name, actor, now)
        .await
        .map_err(adapt)?;
    c.insert(
        &MEMBERSHIP,
        values(id, group, person, role, now, actor, sequence)?,
    )
    .await?;
    let mut m = Membership::new(
        id,
        Revision(1),
        group,
        person.clone(),
        Utc::from_millis(now),
        actor.clone(),
    );
    m.role = role.cloned();
    let entry = HistoryKind::MemberAdded {
        person: person.clone(),
        role: role.cloned(),
    };
    history::append(c, group, actor, now, &entry).await?;
    Ok(m)
}

/// Change the role of a current membership (`None` takes the role away).
///
/// # Errors
/// `NotFound`, `Forbidden`, `Changed`, `Invalid` (role), `LastManager`.
pub async fn set_role(
    c: Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let r = set_role_in(&c, actor, now, id, expected, role).await;
    c.finish(r).await
}

async fn set_role_in(
    c: &Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let mut m = by_id(c, id).await?.membership;
    need(c, m.group, actor, Right::Manage).await?;
    guard_owner(c, actor, &m).await?;
    cas(&m, expected)?;
    if grantable(role)? == Grant::Never {
        return Err(Error::Forbidden {
            group: m.group,
            right: Right::Manage,
        });
    }
    if m.role.as_ref() == role {
        return Ok(m);
    }
    keep_a_manager(c, &m, role).await?;
    c.exec(
        "UPDATE group_membership SET role = ? WHERE id = ?",
        vec![
            crate::codec::opt_text(crate::roles::text_of(role).as_deref()),
            id_value(id),
        ],
    )
    .await?;
    m.revision = envelope::bump(c.inner(), id, expected, None, now)
        .await
        .map_err(adapt)?;
    let entry = HistoryKind::RoleChanged {
        person: m.person.clone(),
        from: m.role.clone(),
        to: role.cloned(),
    };
    history::append(c, m.group, actor, now, &entry).await?;
    m.role = role.cloned();
    Ok(m)
}

/// Leave: the row stays, `until` is set to now.
///
/// # Errors
/// `NotFound` (unknown, trashed group, or already ended), `Forbidden`, `Changed`, `LastManager`.
pub async fn remove(
    c: Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
) -> Result<()> {
    let r = remove_in(&c, actor, now, id, expected).await;
    c.finish(r).await
}

async fn remove_in(
    c: &Tx<'_>,
    actor: &PersonRef,
    now: i64,
    id: ObjectId,
    expected: Revision,
) -> Result<()> {
    let m = by_id(c, id).await?.membership;
    if m.person != *actor {
        need(c, m.group, actor, Right::RemoveMembers).await?;
    }
    guard_owner(c, actor, &m).await?;
    cas(&m, expected)?;
    keep_a_manager(c, &m, None).await?;
    c.exec(
        "UPDATE group_membership SET until = ? WHERE id = ?",
        vec![int(now), id_value(id)],
    )
    .await?;
    envelope::bump(c.inner(), id, expected, None, now)
        .await
        .map_err(adapt)?;
    let entry = HistoryKind::MemberRemoved {
        person: m.person.clone(),
    };
    history::append(c, m.group, actor, now, &entry).await
}
