//! The small writes of the invitation table: a new invitation, a closed one.
//!
//! Pattern: Transaction script parts (each function is one write inside the caller's transaction, with the envelope of the object and
//! the log entry of the group; no rule is decided here, the callers check first).

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    HistoryKind, Invitation, InvitationState, Result, RoleRef,
};
use fs_objects::v5::envelope;

use crate::as2::INVITATION_TYPE;
use crate::codec::{adapt, id_value, int, text};
use crate::registry::INVITATION;
use crate::rows_invitation::values;
use crate::tx::Tx;
use crate::{history, invitation_status};

/// A new invitation: who is invited to which group, with which role and end, and who sends it.
pub struct Sending<'a> {
    pub group: ObjectId,
    pub name: &'a str,
    pub invitee: &'a PersonRef,
    pub role: Option<&'a RoleRef>,
    pub expires: Option<Utc>,
    pub by: &'a PersonRef,
}

/// Put an open invitation in and say so in the log of the group.
///
/// # Errors
/// `Storage`.
pub async fn send(c: &Tx<'_>, now: i64, s: &Sending<'_>) -> Result<Invitation> {
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    envelope::insert(c.inner(), id, INVITATION_TYPE, s.name, s.by, now)
        .await
        .map_err(adapt)?;
    let inv = Invitation {
        id,
        revision: Revision(1),
        group: s.group,
        invitee: s.invitee.clone(),
        role: s.role.cloned(),
        state: InvitationState::Pending,
        expires: s.expires,
        invited_by: s.by.clone(),
        sent: Utc::from_millis(now),
        answered: None,
    };
    c.insert(&INVITATION, values(&inv)?).await?;
    let entry = HistoryKind::Invited {
        invitee: s.invitee.clone(),
    };
    history::append(c, s.group, s.by, now, &entry).await?;
    Ok(inv)
}

/// Close an open invitation in `state` (accepted, declined or revoked): the answer time is now, the revision rises, the log says so.
///
/// # Errors
/// `Storage`, `Changed`.
pub async fn close(
    c: &Tx<'_>,
    now: i64,
    actor: &PersonRef,
    inv: &Invitation,
    state: InvitationState,
) -> Result<Invitation> {
    c.exec(
        "UPDATE group_invitation SET state = ?, answered = ? WHERE id = ?",
        vec![
            text(invitation_status::of(state).word()),
            int(now),
            id_value(inv.id),
        ],
    )
    .await?;
    let revision = envelope::bump(c.inner(), inv.id, inv.revision, None, now)
        .await
        .map_err(adapt)?;
    let mut done = inv.clone();
    done.state = state;
    done.revision = revision;
    done.answered = Some(Utc::from_millis(now));
    let entry = HistoryKind::InvitationClosed {
        invitee: inv.invitee.clone(),
        state,
    };
    history::append(c, inv.group, actor, now, &entry).await?;
    Ok(done)
}
