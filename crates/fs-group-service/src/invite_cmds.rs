//! The commands on invitations: `invitation.send`, `invitation.answer`, `invitation.revoke`.
//!
//! Pattern: Command (one handler object per command, `handler.rs`) over the trait `GroupInvitations` – one command per method of the
//! contract. An invitation is personal: the invitee is a profile or an address that is proposed first (`invitee.rs`); the answer is
//! given by the invited person herself, which is the person of the request, never an argument. A write that names an invitation takes
//! the revision the caller saw as the `expect` of the call.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_group_directory::groups::InvitationOutcome;
use fs_kernel_group_directory::groups::shared::Utc;
use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::Keyed;

use crate::args::{bad, collect};
use crate::commands::done;
use crate::contract::GroupContract;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{COMMAND_INVITATION_ANSWER, COMMAND_INVITATION_REVOKE, COMMAND_INVITATION_SEND};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::invitee::invitee_of;
use crate::nest_args::{
    INVITATION_ANSWER_ARGS, INVITATION_REVOKE_ARGS, INVITATION_SEND_ARGS, expected_of,
    invitation_answer_of, row_of,
};
use crate::write_args::{group_needed, role_of};

/// The end of an invitation a text names (RFC 3339), or none: it does not run out.
fn expires_of(text: Option<&String>) -> Result<Option<Utc>, Refusal> {
    text.map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .map(|t| Utc::parse(t).map_err(|_| bad("expires", "is a time (RFC 3339)")))
        .transpose()
}

/// `invitation.send`: invite a person to a group; the answer is the id of the invitation.
pub(crate) struct Send;

impl Keyed for Send {
    fn key(&self) -> &str {
        COMMAND_INVITATION_SEND
    }
}

impl<G: GroupContract> GroupCommand<G> for Send {
    fn run<'a>(&'a self, unit: &'a Unit<G>, cx: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &INVITATION_SEND_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let p = &*unit.provider;
            let group =
                group_needed(p, c.record.as_deref(), got.get("group"), "group", false).await?;
            let role = role_of(got.get("role").map(String::as_str))?;
            let expires = expires_of(got.get("expires"))?;
            let invitee = invitee_of(cx, &*unit.lookup, &got).await?;
            let made = p
                .invite(group, &invitee, role.as_ref(), expires)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "invitation-sent"))
        })
    }
}

/// `invitation.answer`: the invited person accepts (she joins in one step) or declines.
pub(crate) struct Answer;

impl Keyed for Answer {
    fn key(&self) -> &str {
        COMMAND_INVITATION_ANSWER
    }
}

impl<G: GroupContract> GroupCommand<G> for Answer {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &INVITATION_ANSWER_ARGS)?;
            unit.writable()?;
            let (invitation, expected) = (row_of(c, &got, "invitation")?, expected_of(c)?);
            let answer = invitation_answer_of(&got)?;
            let made = unit
                .provider
                .answer_invitation(invitation, expected, answer)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(joined_or_declined(&made))
        })
    }
}

fn joined_or_declined(o: &InvitationOutcome) -> Applied {
    match o {
        InvitationOutcome::Joined(m) => done(m.id, "invitation-accepted"),
        InvitationOutcome::Declined(i) => done(i.id, "invitation-declined"),
    }
}

/// `invitation.revoke`: the inviter (or who may remove members) takes the invitation back.
pub(crate) struct Revoke;

impl Keyed for Revoke {
    fn key(&self) -> &str {
        COMMAND_INVITATION_REVOKE
    }
}

impl<G: GroupContract> GroupCommand<G> for Revoke {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &INVITATION_REVOKE_ARGS)?;
            unit.writable()?;
            let (invitation, expected) = (row_of(c, &got, "invitation")?, expected_of(c)?);
            let made = unit
                .provider
                .revoke_invitation(invitation, expected)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "invitation-revoked"))
        })
    }
}
