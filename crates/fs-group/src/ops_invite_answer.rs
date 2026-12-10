//! Answering an invitation: `answer_invitation`.
//!
//! Pattern: Transaction script over the pending base. Only the invited person answers (she is the asker the door made, never a
//! parameter). Accepting is ONE transaction: the state change, the membership with `from_invitation` and both log entries stand or
//! fall together. The time is passed in; an invitation past its end cannot be answered: the answer stores it as expired (with its log
//! entry) and commits that, then says `Expired`.

use fs_group_directory::groups::shared::{ObjectId, Revision};
use fs_group_directory::groups::{
    Error, InvitationAnswer, InvitationOutcome, InvitationState, Result, Right,
};

use crate::asker::Asker;
use crate::invitation_status;
use crate::invite_write::close;
use crate::ops_invite::known;
use crate::ops_member::{Joining, Ports, check_joiner, join};
use crate::ops_member_check::{already_there, by_id, cas_revision, group_name};
use crate::roles::Grant;
use crate::tx::Tx;

/// Answer an invitation as the invited person: accept (she joins) or decline.
///
/// # Errors
/// `NotFound`, `NotInvitee`, `Changed`, `InvitationClosed`, `Expired`, and (accepting) the errors of joining: `AiNotMember`,
/// `AiStatusUnknown`, `NotFound(Person)`, `Unavailable(People)`.
pub async fn answer(
    c: Tx<'_>,
    ports: &Ports<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    answer: InvitationAnswer,
) -> Result<InvitationOutcome> {
    let r = answer_in(&c, ports, a, id, expected, answer).await;
    c.finish_kept(r).await
}

async fn answer_in(
    c: &Tx<'_>,
    ports: &Ports<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    answer: InvitationAnswer,
) -> Result<Result<InvitationOutcome>> {
    let inv = known(c, a, id).await?;
    if inv.invitee != *a.actor() {
        return Err(Error::NotInvitee);
    }
    cas_revision(inv.revision, expected)?;
    if let Err(e) = invitation_status::of(inv.state).ensure_open_at(inv.expires, a.now()) {
        // Too late: the expiry is stored once, with its log entry, and the asker is told after the commit.
        if matches!(e, Error::Expired { .. }) {
            close(c, a.now(), a.actor(), &inv, InvitationState::Expired).await?;
            return Ok(Err(e));
        }
        return Err(e);
    }
    if answer == InvitationAnswer::Decline {
        let done = close(c, a.now(), a.actor(), &inv, InvitationState::Declined).await?;
        return Ok(Ok(InvitationOutcome::Declined(done)));
    }
    // The same checks as a direct add, again now: the world may have changed since the invitation was sent. The sender must STILL be
    // a human who holds what sending needed (`AddMembers`, and `Manage` for a role that needs it), else nothing is written.
    let grant = a.grantable(inv.role.as_ref()).await?;
    if grant == Grant::Never {
        return Err(Error::Forbidden {
            group: inv.group,
            right: Right::Manage,
        });
    }
    a.need_sender_still(c, &inv.invited_by, inv.group, Right::AddMembers)
        .await?;
    if grant == Grant::NeedsManage {
        a.need_sender_still(c, &inv.invited_by, inv.group, Right::Manage)
            .await?;
    }
    check_joiner(ports, inv.group, &inv.invitee).await?;
    let membership = match already_there(c, inv.group, &inv.invitee, inv.role.as_ref()).await {
        Err(Error::AlreadyThere(held)) => by_id(c, held).await?.membership,
        Err(e) => return Err(e),
        Ok(()) => {
            let name = group_name(c, inv.group).await?;
            let joining = Joining {
                group: inv.group,
                name: &name,
                person: &inv.invitee,
                role: inv.role.as_ref(),
                by: &inv.invited_by,
                actor: a.actor(),
                from_invitation: Some(inv.id),
            };
            join(c, a.now(), &joining).await?
        }
    };
    close(c, a.now(), a.actor(), &inv, InvitationState::Accepted).await?;
    Ok(Ok(InvitationOutcome::Joined(membership)))
}
