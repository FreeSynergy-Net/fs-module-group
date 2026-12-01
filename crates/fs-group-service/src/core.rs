//! The group module as a `ModuleCore` for `fs_rpc::Guarded`: the forms `rows` (groups, members) and `single-record` (one group)
//! and the reads `group.get`, `group.list`, `group.search`, `group.member.list` and the writes `group.create`, `group.update`,
//! `group.delete`, `group.restore`, `group.member.add`, `group.member.role`, `group.member.remove`, and nothing else.
//!
//! Pattern: Adapter + Factory – binds `FormSource` (`page`, `invoke`) to the traits `GroupRecords` and `GroupMemberships`
//! (generic, so the sample data of `FakeGroups` runs the very same core). The provider is asked FOR EACH REQUEST as the person of
//! the context (`asking`): the core owns no actor that anybody could change meanwhile, so two requests never share one. Rights
//! are asked by `Guarded` (`rules.rs`) and, once more before any read of the store, by `page`.
//! Deviation: `revert` answers `not-revertible` and `changes` is empty (no log in stage 1).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_group::LocalGroups;
use fs_group_directory::groups::shared::PersonRef;
use fs_group_directory::groups::{GroupMemberships, GroupRecords, PersonDirectory};
use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, Invocation, ModuleCore, Page,
    PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER, StepRef,
};

use crate::forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST, COMMAND_MEMBER_ADD,
    COMMAND_MEMBER_LIST, COMMAND_MEMBER_REMOVE, COMMAND_MEMBER_ROLE, COMMAND_RESTORE,
    COMMAND_SEARCH, COMMAND_UPDATE, LEVEL, PROVIDER, Served, refuse, served,
};

/// How the provider is asked for one request: a handle of the person who asks (never shared with another request).
type Asking<G> = Box<dyn Fn(&PersonRef) -> Arc<G> + Send + Sync>;

/// The group module over one provider, the port to the names of people and the rules of who may.
pub struct GroupCore<G> {
    asking: Asking<G>,
    pub(crate) names: Arc<dyn PersonDirectory>,
    rules: Box<dyn RightsRules>,
    sample: bool,
}

impl GroupCore<LocalGroups> {
    /// The module over the local store: every request gets its OWN handle (`LocalGroups::as_actor`, same store, own actor),
    /// asked as the person of its context.
    #[must_use]
    pub fn local(
        groups: Arc<LocalGroups>,
        names: Arc<dyn PersonDirectory>,
        rules: Box<dyn RightsRules>,
    ) -> Self {
        let asking = Box::new(move |who: &PersonRef| Arc::new(groups.as_actor(who.clone())));
        Self {
            asking,
            names,
            rules,
            sample: false,
        }
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCore<G> {
    /// The module over a provider that has one fixed asker of its own (the sample data of `FakeGroups`): every request is
    /// served by the same provider. The sample is read only, `hello` says `fake`.
    #[must_use]
    pub fn sample(
        groups: Arc<G>,
        names: Arc<dyn PersonDirectory>,
        rules: Box<dyn RightsRules>,
    ) -> Self {
        Self {
            asking: Box::new(move |_| Arc::clone(&groups)),
            names,
            rules,
            sample: true,
        }
    }

    pub(crate) fn is_sample(&self) -> bool {
        self.sample
    }

    /// A write is refused on the sample data (read only).
    pub(crate) fn writable(&self) -> Result<(), Refusal> {
        if self.sample {
            return Err(refuse(
                "forbidden",
                403,
                "the sample data is read only, nothing is written",
            ));
        }
        Ok(())
    }

    /// The provider as asked by the person of this request.
    pub(crate) fn asked(&self, cx: &Context) -> Arc<G> {
        (self.asking)(&cx.person)
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> ModuleCore for GroupCore<G> {
    fn level(&self) -> u32 {
        LEVEL
    }

    /// `group`, or `fake` (`SAMPLE_PROVIDER`) for the sample data: a host shows it as sample data, never as real.
    fn provider(&self) -> &str {
        if self.sample {
            SAMPLE_PROVIDER
        } else {
            PROVIDER
        }
    }

    fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        let Some(form) = served(&q.form) else {
            return Err(refuse(
                "unknown-form",
                404,
                "this module draws rows@1.0.0 (groups, members) and single-record@1.2.0 (one group)",
            ));
        };
        if self.rules.hidden(cx, "", "").is_some() {
            return Ok(Page::default());
        }
        let provider = self.asked(cx);
        match form {
            Served::Rows if q.scope.starts_with(crate::forms::SCOPE_MEMBERS) => {
                self.members_page(&provider, &q).await
            }
            Served::Rows => self.groups_page(&provider, &q).await,
            Served::Record => self.record_page(&provider, &q.scope).await,
        }
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "this module has no image or file field",
        ))
    }

    async fn apply(&self, cx: &Context, c: Invocation) -> Result<Applied, Refusal> {
        let provider = self.asked(cx);
        match c.command.as_str() {
            COMMAND_GET => self.get(&provider, &c).await,
            COMMAND_LIST => self.list(&provider, &c).await,
            COMMAND_SEARCH => self.search(&provider, &c).await,
            COMMAND_MEMBER_LIST => self.member_list(&provider, &c).await,
            COMMAND_CREATE => self.create(&provider, &c).await,
            COMMAND_UPDATE => self.update(&provider, &c).await,
            COMMAND_DELETE => self.delete(&provider, &c).await,
            COMMAND_RESTORE => self.restore(&provider, &c).await,
            COMMAND_MEMBER_ADD => self.member_add(&provider, cx, &c).await,
            COMMAND_MEMBER_ROLE => self.member_role(&provider, &c).await,
            COMMAND_MEMBER_REMOVE => self.member_remove(&provider, &c).await,
            other => Err(refuse(
                "unknown-command",
                404,
                format!("no command {other:?}"),
            )),
        }
    }

    async fn revert(
        &self,
        _cx: &Context,
        _change: &str,
        _step: StepRef,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "taking back comes with the log of the module",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // No change feed yet: the answer of a command tells the new record.
    }
}
