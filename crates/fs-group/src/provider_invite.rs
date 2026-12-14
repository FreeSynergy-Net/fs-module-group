//! `GroupInvitations` for `LocalGroups`: one line per method, the work is in `ops_invite`, `ops_invite_answer` and `query_invite`.
//!
//! Pattern: Adapter (trait to the typed store). The asker (who, when, the lifetime of the profile) travels as one `Asker` made at
//! the door; the ports are the people book and the facts, as for a direct add.

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    GroupInvitations, Invitation, InvitationAnswer, InvitationOutcome, Result, RoleRef,
};

use crate::ops_member::Ports;
use crate::provider::LocalGroups;
use crate::{ops_invite, ops_invite_answer, query_invite};

#[async_trait]
impl GroupInvitations for LocalGroups {
    async fn invitations(&self, group: ObjectId) -> Result<Vec<Invitation>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_invite::invitations(&self.store.read().await, &a, group).await
    }

    async fn my_invitations(&self) -> Result<Vec<Invitation>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_invite::mine(&self.store.read().await, &a).await
    }

    async fn invite(
        &self,
        group: ObjectId,
        invitee: &PersonRef,
        role: Option<&RoleRef>,
        expires: Option<Utc>,
    ) -> Result<Invitation> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        let ports = Ports {
            people: self.people.as_deref(),
            facts: self.facts.as_ref(),
        };
        ops_invite::invite(
            self.store.begin().await?,
            &ports,
            &a,
            group,
            invitee,
            role,
            expires,
        )
        .await
    }

    async fn answer_invitation(
        &self,
        invitation: ObjectId,
        expected: Revision,
        answer: InvitationAnswer,
    ) -> Result<InvitationOutcome> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        let ports = Ports {
            people: self.people.as_deref(),
            facts: self.facts.as_ref(),
        };
        ops_invite_answer::answer(
            self.store.begin().await?,
            &ports,
            &a,
            invitation,
            expected,
            answer,
        )
        .await
    }

    async fn revoke_invitation(
        &self,
        invitation: ObjectId,
        expected: Revision,
    ) -> Result<Invitation> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_invite::revoke(self.store.begin().await?, &a, invitation, expected).await
    }
}
