//! `GroupNestings` for `LocalGroups`: one line per method, the work is in `ops_nest`, `ops_nest_request` and `query_nest`.
//!
//! Pattern: Adapter (trait to the typed store). The asking person, the clock and the depth limit travel as one `Asker`; whether
//! the asker is a human comes from the facts port. Limits said once: the mirror is not part of this
//! step, and which groups an asker may not know of is the one object `Visibility` (built here, once per call).

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef, Revision};
use fs_kernel_group_directory::groups::{
    GroupNestings, NestOutcome, Nesting, NestingEffect, NestingMode, NestingRequest, NestingSide,
    RequestAnswer, RequestSide, Result,
};

use crate::asker::{Asker, Terms};
use crate::provider::LocalGroups;
use crate::visibility::Visibility;
use crate::{ops_nest, ops_nest_request, query_nest};

impl LocalGroups {
    /// Who asks for this call, with the clock and the depth limit.
    ///
    /// # Errors
    /// `Storage`; `Unavailable(People)` when an asker who is not a human meets a role book that cannot answer (a port that fails for the
    /// facts means "not a human").
    pub(crate) async fn asker<'a>(&self, me: &'a PersonRef) -> Result<Asker<'a>> {
        let human = crate::asker::named_human(self.facts.as_ref(), me).await;
        let seen = Visibility::of(&self.store, human, self.roles.as_ref()).await?;
        Ok(Asker::new(
            me,
            human,
            Terms {
                now: self.clock.now(),
                limit: self.depth,
                invitation_lifetime: self.invitation_lifetime,
            },
            seen,
            self.roles.clone(),
            self.facts.clone(),
        ))
    }
}

#[async_trait]
impl GroupNestings for LocalGroups {
    async fn request_nesting(
        &self,
        child: ObjectId,
        parent: ObjectId,
        mode: NestingMode,
    ) -> Result<NestOutcome> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest::request(self.store.begin().await?, &a, child, parent, mode).await
    }

    async fn nesting_effect(
        &self,
        child: ObjectId,
        parent: ObjectId,
        mode: NestingMode,
    ) -> Result<NestingEffect> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest::effect(&self.store.read().await, &a, child, parent, mode).await
    }

    async fn nestings(&self, group: ObjectId, side: NestingSide) -> Result<Vec<Nesting>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_nest::nestings(&self.store.read().await, &a, group, side).await
    }

    async fn nesting_requests(
        &self,
        group: ObjectId,
        side: RequestSide,
    ) -> Result<Vec<NestingRequest>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest_request::list(&self.store.read().await, &a, group, side).await
    }

    async fn answer_nesting_request(
        &self,
        request: ObjectId,
        expected: Revision,
        answer: RequestAnswer,
    ) -> Result<NestingRequest> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest_request::answer(self.store.begin().await?, &a, request, expected, answer).await
    }

    async fn withdraw_nesting_request(
        &self,
        request: ObjectId,
        expected: Revision,
    ) -> Result<NestingRequest> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest_request::withdraw(self.store.begin().await?, &a, request, expected).await
    }

    async fn change_nesting_mode(
        &self,
        nesting: ObjectId,
        expected: Revision,
        mode: NestingMode,
    ) -> Result<NestOutcome> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest::change_mode(self.store.begin().await?, &a, nesting, expected, mode).await
    }

    async fn remove_nesting(&self, nesting: ObjectId, expected: Revision) -> Result<()> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_nest::remove(self.store.begin().await?, &a, nesting, expected).await
    }

    async fn ancestors(&self, id: ObjectId) -> Result<Vec<ObjectId>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_nest::reach(&self.store.read().await, &a, id, true).await
    }

    async fn descendants(&self, id: ObjectId) -> Result<Vec<ObjectId>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_nest::reach(&self.store.read().await, &a, id, false).await
    }
}
