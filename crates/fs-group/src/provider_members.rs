//! `GroupMemberships` for `LocalGroups`: one line per method, the work is in `ops_member` and `query_member`.
//!
//! Pattern: Adapter (trait to the typed store). Limits, said once: the effective members come from the rule crate over the
//! nesting edges, rights are the asker's own levels, the AI rules of membership are not enforced yet; a person is known when
//! the `PersonDirectory` port displays her.

use async_trait::async_trait;
use fs_group_directory::groups::shared::{ObjectId, Page, PersonRef, Place, Revision};
use fs_group_directory::groups::{
    EffectiveGroup, EffectiveMember, GroupMemberships, MemberFilter, Membership, Result, RoleRef,
};

use crate::ops_member::{self, Ports};
use crate::provider::LocalGroups;
use crate::query_member;

#[async_trait]
impl GroupMemberships for LocalGroups {
    async fn members(
        &self,
        group: ObjectId,
        filter: MemberFilter,
        after: Option<&Place>,
        size: usize,
    ) -> Result<Page<Membership>> {
        let me = self.actor();
        query_member::members(&self.store.read().await, &me, group, filter, after, size).await
    }

    async fn effective_members(
        &self,
        group: ObjectId,
        after: Option<&Place>,
        size: usize,
    ) -> Result<Page<EffectiveMember>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_member::effective(&self.store.read().await, &a, group, after, size).await
    }

    async fn add_member(
        &self,
        group: ObjectId,
        person: &PersonRef,
        role: Option<&RoleRef>,
    ) -> Result<Membership> {
        ops_member::add(
            self.store.begin().await?,
            &Ports {
                people: self.people.as_deref(),
                facts: self.facts.as_ref(),
            },
            &self.actor(),
            self.clock.now(),
            group,
            person,
            role,
        )
        .await
    }

    async fn set_role(
        &self,
        membership: ObjectId,
        expected: Revision,
        role: Option<&RoleRef>,
    ) -> Result<Membership> {
        ops_member::set_role(
            self.store.begin().await?,
            &self.actor(),
            self.clock.now(),
            membership,
            expected,
            role,
        )
        .await
    }

    async fn remove_member(&self, membership: ObjectId, expected: Revision) -> Result<()> {
        ops_member::remove(
            self.store.begin().await?,
            &self.actor(),
            self.clock.now(),
            membership,
            expected,
        )
        .await
    }

    async fn groups_of(&self, person: &PersonRef) -> Result<Vec<EffectiveGroup>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_member::groups_of(&self.store.read().await, &a, person).await
    }
}
