//! `GroupRights` and `GroupLog` for `LocalGroups`: one line per method, the work is in `ops_right`, `query_right` and `query_log`.
//!
//! Pattern: Adapter (trait to the typed store). The facts port tells whether a holder or an asked person is a human; a port that
//! fails means "not known" (in doubt no). The log is written by the writes themselves (`history`), here it is only read.

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::{ObjectId, Page, PersonRef, Place, Revision};
use fs_kernel_group_directory::groups::{
    Change, Decision, Grant, GroupLog, GroupRights, HistoryEntry, Result, Right,
};

use crate::provider::LocalGroups;
use crate::{ops_right, query_log, query_right};

impl LocalGroups {
    /// What the facts port says of `who`: `Some(true)` an AI, `Some(false)` a human, `None` not known (also a failing port).
    async fn agent_of(&self, who: &PersonRef) -> Option<bool> {
        self.facts.is_agent(who).await.ok().flatten()
    }
}

#[async_trait]
impl GroupRights for LocalGroups {
    async fn grants(&self, group: ObjectId) -> Result<Vec<Grant>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_right::grants_of(&self.store.read().await, &a, group).await
    }

    async fn grant(&self, group: ObjectId, holder: &PersonRef, right: Right) -> Result<Grant> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        let agent = self.agent_of(holder).await;
        ops_right::grant(self.store.begin().await?, &a, agent, group, holder, right).await
    }

    async fn revoke_grant(&self, grant: ObjectId, expected: Revision) -> Result<()> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        ops_right::revoke(self.store.begin().await?, &a, grant, expected).await
    }

    async fn may_do(&self, group: ObjectId, who: &PersonRef, right: Right) -> Result<Decision> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        let agent = self.agent_of(who).await;
        query_right::may_do(&self.store.read().await, &a, agent, group, who, right).await
    }

    async fn my_rights(&self, group: ObjectId) -> Result<Vec<Right>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_right::my_rights(&self.store.read().await, &a, group).await
    }
}

#[async_trait]
impl GroupLog for LocalGroups {
    async fn changes(&self, since: Option<&Place>, size: usize) -> Result<Page<Change>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_log::changes(&self.store.read().await, &a, since, size).await
    }

    async fn history(
        &self,
        group: ObjectId,
        after: Option<&Place>,
        size: usize,
    ) -> Result<Page<HistoryEntry>> {
        let me = self.actor();
        let a = self.asker(&me).await?;
        query_log::history(&self.store.read().await, &a, group, after, size).await
    }
}
