//! Sending and revoking an invitation: `invite`, `revoke_invitation`.
//!
//! Pattern: Transaction script over the pending base (the state objects of `invitation_status` decide what can still be done).
//! An invitation is personal to a person the people port knows: a human without an entry is proposed by whoever sends the address
//! (`PersonDirectory::propose`), never named by a free address here. An AI never invites or revokes (it holds no right here), and
//! a group an AI may not know answers `NotFound` first, also for the ids of its invitations.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    Error, Field, FieldProblem, Invitation, InvitationState, Missing, ProblemKind, Result, Right,
    RoleRef,
};

use crate::asker::Asker;
use crate::invite_write::{Sending, send};
use crate::ops_member::{Ports, check_joiner};
use crate::ops_member_check::{already_there, cas_revision};
use crate::roles::Grant;
use crate::tx::Tx;
use crate::{invitation_status, invite_write, rows_invitation};

/// The invitation `id` whose group the asker may know of; else `NotFound(Invitation)` (never a hint that it exists).
pub async fn known(c: &Tx<'_>, a: &Asker<'_>, id: ObjectId) -> Result<Invitation> {
    let missing = || Error::NotFound(Missing::Invitation(id));
    let inv = rows_invitation::load(c, id).await?.ok_or_else(missing)?;
    a.open(c, inv.group).await.map_err(|_| missing())?;
    Ok(inv)
}

/// Invite `invitee` to `group` with an optional role and end.
///
/// # Errors
/// `NotFound` (group, person), `Forbidden`, `WrongArt`, `Invalid` (role, end in the past), `AiNotMember`, `AiStatusUnknown`,
/// `AlreadyThere` (a member with this role, or an open invitation: the id of that one), `Unavailable(People)`.
pub async fn invite(
    c: Tx<'_>,
    ports: &Ports<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    invitee: &PersonRef,
    role: Option<&RoleRef>,
    expires: Option<Utc>,
) -> Result<Invitation> {
    let r = invite_in(&c, ports, a, group, invitee, role, expires).await;
    c.finish(r).await
}

async fn invite_in(
    c: &Tx<'_>,
    ports: &Ports<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    invitee: &PersonRef,
    role: Option<&RoleRef>,
    expires: Option<Utc>,
) -> Result<Invitation> {
    let row = a.open(c, group).await?;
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
    check_joiner(ports, group, invitee).await?;
    if expires.is_some_and(|t| t.millis() <= a.now()) {
        return Err(Error::Invalid(vec![FieldProblem {
            field: Field::Expires,
            problem: ProblemKind::InPast,
        }]));
    }
    already_there(c, group, invitee, role).await?;
    for held in rows_invitation::of_group(c, group).await? {
        let open = invitation_status::at(held.state, held.expires, a.now()).is_open();
        if open && held.invitee == *invitee && held.role.as_ref() == role {
            return Err(Error::AlreadyThere(held.id));
        }
    }
    let sending = Sending {
        group,
        name: &row.group.name,
        invitee,
        role,
        expires: a.deadline(expires),
        by: a.actor(),
    };
    send(c, a.now(), &sending).await
}

/// Revoke an open invitation: who invited, or whoever holds `RemoveMembers`.
///
/// # Errors
/// `NotFound`, `Forbidden(RemoveMembers)`, `Changed`, `InvitationClosed`.
pub async fn revoke(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
) -> Result<Invitation> {
    let r = revoke_in(&c, a, id, expected).await;
    c.finish(r).await
}

async fn revoke_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
) -> Result<Invitation> {
    let inv = known(c, a, id).await?;
    if inv.invited_by != *a.actor() || !a.is_human() {
        a.need_write(c, inv.group, Right::RemoveMembers).await?;
    }
    cas_revision(inv.revision, expected)?;
    invitation_status::at(inv.state, inv.expires, a.now()).ensure_open()?;
    invite_write::close(c, a.now(), a.actor(), &inv, InvitationState::Revoked).await
}
