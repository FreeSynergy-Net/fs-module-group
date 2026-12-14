//! Reading invitations: the list of a group, and the open ones of the asking person.
//!
//! Pattern: Query object over the invitation table. The state of every invitation is read AT the time of the call through the state
//! objects (an open one past its end reads as expired); a group an AI may not know is `NotFound`, and an invitee sees only her own.

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{Invitation, InvitationState, Result, Right};

use crate::asker::Asker;
use crate::invitation_status::at;
use crate::rows_invitation::{of_group, of_invitee};
use crate::standing::need;
use crate::tx::Tx;

/// The invitations of `group` as they read now, newest first (`Read` needed).
///
/// # Errors
/// `NotFound`, `Forbidden(Read)`.
pub async fn invitations(c: &Tx<'_>, a: &Asker<'_>, group: ObjectId) -> Result<Vec<Invitation>> {
    a.open(c, group).await?;
    need(c, group, a.actor(), Right::Read).await?;
    Ok(of_group(c, group)
        .await?
        .into_iter()
        .map(|i| read_at(a, i))
        .collect())
}

/// The open invitations of the asking person, newest first (of groups she may know of).
///
/// # Errors
/// `Storage`.
pub async fn mine(c: &Tx<'_>, a: &Asker<'_>) -> Result<Vec<Invitation>> {
    let mut out = Vec::new();
    for i in of_invitee(c, a.actor()).await? {
        if a.open(c, i.group).await.is_ok() {
            let seen = read_at(a, i);
            if seen.state == InvitationState::Pending {
                out.push(seen);
            }
        }
    }
    Ok(out)
}

fn read_at(a: &Asker<'_>, mut i: Invitation) -> Invitation {
    i.state = at(i.state, i.expires, a.now()).state();
    i
}
