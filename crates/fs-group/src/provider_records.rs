//! `GroupRecords` for `LocalGroups`: one line per method, the work is in `ops_group`, `ops_trash` and `query`.
//!
//! Pattern: Adapter (trait to the typed store). Stage 1 limits, said once: an asking AI is not known (no people port,
//! so `AgentNotAdmin` is not enforced; the conformance rules for it are skipped), nesting does not exist yet (`ChildrenOf` is empty).

use async_trait::async_trait;
use fs_group_directory::groups::shared::{ObjectId, Page, Place, Reference, Revision};
use fs_group_directory::groups::{
    Deleted, Group, GroupDraft, GroupPatch, GroupQuery, GroupRecords, GroupSummary, Result,
};
use fs_group_directory::id_of_reference;

use crate::provider::LocalGroups;
use crate::{ops_group, ops_trash, query};

#[async_trait]
impl GroupRecords for LocalGroups {
    async fn list(
        &self,
        q: &GroupQuery,
        after: Option<&Place>,
        size: usize,
    ) -> Result<Page<GroupSummary>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query::list(&self.store.read().await, &a, q, after, size).await
    }

    async fn get(&self, id: ObjectId) -> Result<Option<Group>> {
        query::get(&self.store.read().await, id).await
    }

    async fn get_by_reference(&self, reference: &Reference) -> Result<Option<Group>> {
        match id_of_reference(reference) {
            Some(id) => self.get(id).await,
            None => Ok(None),
        }
    }

    async fn create(&self, draft: GroupDraft) -> Result<Group> {
        ops_group::create(
            self.store.begin().await?,
            &self.actor(),
            self.clock.now(),
            draft,
        )
        .await
    }

    async fn update(&self, id: ObjectId, expected: Revision, patch: GroupPatch) -> Result<Group> {
        ops_group::update(
            self.store.begin().await?,
            &self.actor(),
            self.clock.now(),
            id,
            expected,
            patch,
        )
        .await
    }

    async fn delete(&self, id: ObjectId, expected: Revision) -> Result<Deleted> {
        ops_trash::delete(
            self.store.begin().await?,
            &self.actor(),
            self.clock.now(),
            id,
            expected,
        )
        .await
    }

    async fn restore(&self, id: ObjectId) -> Result<Group> {
        ops_trash::restore(
            self.store.begin().await?,
            self.depth,
            &self.actor(),
            self.clock.now(),
            id,
        )
        .await
    }
}
