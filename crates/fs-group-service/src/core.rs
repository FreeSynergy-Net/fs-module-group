//! The group module as a `ModuleCore` for `fs_rpc::Guarded`: the forms `rows` (groups, members) and `single-record` (one group)
//! and the reads `group.get`, `group.list`, `group.search`, `group.member.list` and the writes `group.create`, `group.update`,
//! `group.delete`, `group.restore`, `group.member.add`, `group.member.role`, `group.member.remove`, and nothing else.
//!
//! Pattern: Adapter + Factory – binds `FormSource` (`page`, `invoke`) to the traits `GroupRecords` and `GroupMemberships`
//! (generic, so the sample data of `FakeGroups` runs the very same core). The provider is asked FOR EACH REQUEST as the person of
//! the context (`asking`): the core owns no actor that anybody could change meanwhile, so two requests never share one. Rights
//! are asked by `Guarded` (`rules.rs`) and, once more before any read of the store, by `page`. A command is a handler object
//! (`handler.rs`, pattern Command in a Registry): `apply` only looks it up.
//! Deviation: nothing can be taken back by a change yet (no log in stage 1): `changes` is empty and `command_of` names nothing, so
//! the door answers `unknown-change` to every revert.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::rc::Rc;
use std::sync::Arc;

use fs_group::LocalGroups;
use fs_kernel_person_directory::PersonLookup;

use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context, Declaration,
    ModuleCore, ModuleRead, Page, PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER, StepRef,
};
use fs_kernel_interfaces::object::Stamped;
use fs_kernel_module::{CommandKind, declaration, read_commands};
use fs_kernel_types::Utc;

use crate::contract::GroupContract;
use crate::forms::{LEVEL, PROVIDER, Served, refuse, served};
use crate::handler::{Handlers, Unit, handlers};
use crate::scope::{Readings, head_of, readings};
use crate::shower::Shower;

/// How the provider is asked for one request: a handle of the person who asks (never shared with another request).
type Asking<G> = Box<dyn Fn(&PersonRef) -> Arc<G> + Send + Sync>;

/// The group module over one provider, the port to the names of people and the rules of who may.
pub struct GroupCore<G> {
    asking: Asking<G>,
    /// The people as the consumer role `PersonLookup` (never the stand-in port itself).
    pub(crate) lookup: Arc<dyn PersonLookup>,
    rules: Box<dyn RightsRules>,
    sample: bool,
    /// Whether there is a way to ask about people at all; without it no name is shown and nobody is offered to be added.
    people: bool,
    declared: Declaration,
    commands: Handlers<G>,
    readings: Rc<Readings<G>>,
}

/// What `catalog/commands.json` declares, from the copy the crate embeds (a test holds the two equal).
fn declared() -> Declaration {
    // `declaration` reads the key, kind, activity and the flags; record or set plays no part in it
    let commands = read_commands(include_str!("../data/commands.json"), |_| CommandKind::Set)
        .expect("the embedded commands.json reads");
    declaration(&commands).expect("the embedded commands.json declares every command completely")
}

impl GroupCore<LocalGroups> {
    /// The module over the local store: every request gets its OWN handle (`LocalGroups::as_actor`, same store, own actor),
    /// asked as the person of its context.
    #[must_use]
    pub fn local(
        groups: Arc<LocalGroups>,
        names: Arc<dyn PersonLookup>,
        rules: Box<dyn RightsRules>,
    ) -> Self {
        let asking = Box::new(move |who: &PersonRef| Arc::new(groups.as_actor(who.clone())));
        Self {
            asking,
            lookup: names,
            rules,
            sample: false,
            people: true,
            commands: handlers(),
            readings: Rc::new(readings()),
            declared: declared(),
        }
    }
}

impl<G: GroupContract> GroupCore<G> {
    /// The module over a provider that has one fixed asker of its own (the sample data of `FakeGroups`): every request is
    /// served by the same provider. The sample is read only, `hello` says `fake`.
    #[must_use]
    pub fn sample(
        groups: Arc<G>,
        names: Arc<dyn PersonLookup>,
        rules: Box<dyn RightsRules>,
    ) -> Self {
        Self {
            asking: Box::new(move |_| Arc::clone(&groups)),
            lookup: names,
            rules,
            sample: true,
            people: true,
            commands: handlers(),
            readings: Rc::new(readings()),
            declared: declared(),
        }
    }

    /// The module with no way to the people ([`NoPeople`](crate::no_people::NoPeople) is behind its port): it offers no
    /// `group.member.add` and shows no member name.
    #[cfg(feature = "maker")]
    #[must_use]
    pub(crate) fn without_people(mut self) -> Self {
        self.people = false;
        self
    }

    /// Who says the names of people for the rows of a request.
    pub(crate) fn shower(&self) -> Shower {
        Shower::new(Arc::clone(&self.lookup), self.people)
    }

    pub(crate) fn has_people(&self) -> bool {
        self.people
    }

    pub(crate) fn is_sample(&self) -> bool {
        self.sample
    }

    /// The provider as asked by the person of this request.
    pub(crate) fn asked(&self, cx: &Context) -> Arc<G> {
        (self.asking)(cx.person())
    }
}

impl<G: GroupContract> ModuleRead for GroupCore<G> {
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

    fn declared(&self) -> &Declaration {
        &self.declared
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
        if let (Served::Rows, Some(reading)) = (form, self.readings.get(head_of(&q.scope))) {
            return self.reading_page(reading, &provider, &q).await;
        }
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

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // No change feed yet: the answer of a command tells the new record.
    }
}

impl<G: GroupContract> ModuleCore for GroupCore<G> {
    async fn apply(&self, sent: &Stamped) -> Result<Applied, Refusal> {
        let (cx, c) = (sent.who(), &sent.command().what);
        let unit = Unit {
            provider: self.asked(cx),
            sample: self.sample,
            shower: self.shower(),
            lookup: Arc::clone(&self.lookup),
            readings: Rc::clone(&self.readings),
        };
        let Some(handler) = self.commands.get(&c.command) else {
            return Err(refuse(
                "unknown-command",
                404,
                format!("no command {:?}", c.command),
            ));
        };
        let done = handler.run(&unit, cx, c).await;
        if let Err(why) = &done {
            // The host line names only the kind and status; the reason of a refusal goes to the log of the service (no personal data).
            eprintln!("{}", crate::errors::log_line(&c.command, why));
        }
        done
    }

    /// No change of this module is recorded yet. The door gets no further than `command_of`, which names nothing.
    async fn revert(
        &self,
        _cleared: ClearedRevert<'_>,
        _step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "taking back comes with the log of the module",
        ))
    }

    /// No change is recorded with its command (`changes` is empty): `None` for every change and every caller.
    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}
