//! Joining, changing the role and leaving: one transaction each over the envelope and the membership row.
//!
//! Pattern: Transaction script (check in the order of the contract, then write; compare-and-set on the revision of the
//! membership's envelope). Leaving keeps the row and sets `until`; joining again is a new row. Stage 1 limits, said once:
//! rights are the levels of the asker's own memberships (`standing`), no grants, no nesting; the AI rules need the people
//! port's `PersonFacts` and are not enforced yet (a card), the person must be known to the `PersonDirectory` port.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    Error, HistoryKind, Membership, Missing, PersonFacts, Result, Right, RoleRef, Unreachable,
};
use fs_kernel_person_directory::PersonLookup;
use fs_objects::v5::envelope;

use crate::as2::MEMBERSHIP_TYPE;
use crate::asker::Asker;
use crate::codec::{adapt, id_value, int};
use crate::history;
use crate::ops_member_check::{
    already_there, by_id, cas, check_shape, group_name, guard_owner, keep_a_manager, next_sequence,
};
use crate::registry::MEMBERSHIP;
use crate::roles::Grant;
use crate::rows_member::{New, values};
use crate::tx::Tx;

/// The ports `add` asks: the people (names; optional) and the facts (who is a human; always there).
pub struct Ports<'a> {
    pub people: Option<&'a dyn PersonLookup>,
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
    a: &Asker<'_>,
    group: ObjectId,
    person: &PersonRef,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let r = add_in(&c, ports, a, group, person, role).await;
    c.finish(r).await
}

async fn add_in(
    c: &Tx<'_>,
    ports: &Ports<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    person: &PersonRef,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    a.not_hidden(group)?;
    let (actor, now) = (a.actor(), a.now());
    let name = group_name(c, group).await?;
    a.need_write(c, group, Right::AddMembers).await?;
    match a.grantable(role).await? {
        Grant::Plain => {}
        Grant::NeedsManage => a.need_write(c, group, Right::Manage).await?,
        Grant::Never => {
            return Err(Error::Forbidden {
                group,
                right: Right::Manage,
            });
        }
    }
    check_joiner(ports, group, person).await?;
    already_there(c, group, person, role).await?;
    let new = Joining {
        group,
        name: &name,
        person,
        role,
        by: actor,
        actor,
        from_invitation: None,
    };
    join(c, now, &new).await
}

/// Whether `person` may join a group at all: a person (not a group), known to the people port, and named a human by the facts port.
///
/// # Errors
/// `WrongArt`, `Invalid`, `Unavailable(People)`, `NotFound(Person)`, `AiNotMember`, `AiStatusUnknown`.
pub async fn check_joiner(ports: &Ports<'_>, group: ObjectId, person: &PersonRef) -> Result<()> {
    check_shape(person)?;
    let Some(book) = ports.people else {
        return Err(Error::Unavailable(Unreachable::People));
    };
    if book
        .display(person)
        .await
        .map_err(|_| Error::Unavailable(Unreachable::People))?
        .is_none()
    {
        return Err(Error::NotFound(Missing::Person(person.id.clone())));
    }
    // Only a person the facts port names as a human joins: an AI never, an unknown status or a failing port: refused, not labelled.
    match ports.facts.is_agent(person).await {
        Ok(Some(false)) => Ok(()),
        Ok(Some(true)) => Err(Error::AiNotMember { group }),
        _ => Err(Error::AiStatusUnknown),
    }
}

/// A person joining a group: the one way a membership row is born (a direct add, or the acceptance of an invitation).
pub struct Joining<'a> {
    pub group: ObjectId,
    pub name: &'a str,
    pub person: &'a PersonRef,
    pub role: Option<&'a RoleRef>,
    /// Who added her (the inviter, for an invitation).
    pub by: &'a PersonRef,
    /// Who does it now (the same person, or the invited person who accepts).
    pub actor: &'a PersonRef,
    pub from_invitation: Option<ObjectId>,
}

/// Write the membership and its log entry (the checks were made by the caller, in its own transaction).
///
/// # Errors
/// `Storage`.
pub async fn join(c: &Tx<'_>, now: i64, j: &Joining<'_>) -> Result<Membership> {
    let sequence = next_sequence(c, j.group).await?;
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, MEMBERSHIP_TYPE, j.name, j.actor, now)
        .await
        .map_err(adapt)?;
    c.insert(
        &MEMBERSHIP,
        values(&New {
            id,
            group: j.group,
            person: j.person,
            role: j.role,
            since: now,
            by: j.by,
            sequence,
            from_invitation: j.from_invitation,
        })?,
    )
    .await?;
    let mut m = Membership::new(
        id,
        Revision(1),
        j.group,
        j.person.clone(),
        Utc::from_millis(now),
        j.by.clone(),
    );
    m.role = j.role.cloned();
    m.from_invitation = j.from_invitation;
    let entry = HistoryKind::MemberAdded {
        person: j.person.clone(),
        role: j.role.cloned(),
    };
    history::append(c, j.group, j.actor, now, &entry).await?;
    Ok(m)
}

/// Change the role of a current membership (`None` takes the role away).
///
/// # Errors
/// `NotFound`, `Forbidden`, `Changed`, `Invalid` (role), `LastManager`.
pub async fn set_role(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let r = set_role_in(&c, a, id, expected, role).await;
    c.finish(r).await
}

async fn set_role_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    role: Option<&RoleRef>,
) -> Result<Membership> {
    let (actor, now) = (a.actor(), a.now());
    let mut m = by_id(c, id).await?.membership;
    known_membership(a, &m)?;
    a.need_write(c, m.group, Right::Manage).await?;
    guard_owner(c, actor, &m).await?;
    cas(&m, expected)?;
    if a.grantable(role).await? == Grant::Never {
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
pub async fn remove(c: Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let r = remove_in(&c, a, id, expected).await;
    c.finish(r).await
}

async fn remove_in(c: &Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let (actor, now) = (a.actor(), a.now());
    let m = by_id(c, id).await?.membership;
    known_membership(a, &m)?;
    if m.person != *actor {
        a.need_write(c, m.group, Right::RemoveMembers).await?;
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

/// A membership of a group hidden from the asker is `NotFound` of its own kind, the word for a membership that does not exist.
fn known_membership(a: &Asker<'_>, m: &Membership) -> Result<()> {
    a.not_hidden(m.group)
        .map_err(|_| Error::NotFound(Missing::Membership(m.id)))
}
