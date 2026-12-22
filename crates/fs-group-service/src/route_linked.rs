//! The route over the READ LINK of a linked program: the listed-neighbour read of the module person (`readable_by ["group"]` there,
//! `Maker::reads()` here).
//!
//! Pattern: Active Object (a Proxy whose calls become messages) over `Dispatch` – the router of the start value is `Rc` and its
//! questions are not `Send`, the ports of this module are. So the router stays in ONE task on the `LocalSet` of the program, and
//! the route sends it the question over a channel and waits for the answer. The task only READS a page of a published kind; it
//! can never send a command (the link is read-only, a bot seat that stands for nobody). FAIL CLOSED: no task, a task that
//! ended, a refusal of the link or a wrong answer is [`RouteDown`]. Deviation: none.

use fs_kernel_interfaces::object::{CheckedName as _, KindName};
use std::rc::Rc;

use async_trait::async_trait;
use fs_kernel_interfaces::module::{Page, PageQuery};
use fs_kernel_interfaces::object::{Dispatch as _, Router};
use fs_kernel_types::{BasicValue as _, Reference};
use tokio::sync::{mpsc, oneshot};

use crate::person_route::{
    FORM_RECORD, KIND_FACTS, KIND_PERSON, PersonRoute, RouteDown, facts_id, facts_in, name_in,
};
use fs_kernel_person_directory::PersonFactsAnswer;

/// One question for the task that holds the router: the kind, the scope, and where the page goes.
struct Read {
    kind: &'static str,
    scope: String,
    reply: oneshot::Sender<Result<Page, RouteDown>>,
}

/// The module person read over the neighbour link of the start value.
pub struct LinkedRoute {
    asks: mpsc::Sender<Read>,
}

impl LinkedRoute {
    /// Take the neighbour link of `router`, if the module person answers on it; call it inside the `LocalSet` of the program.
    /// `None` where no neighbour is wired (or the person does not answer as published): the module then has no way to people.
    ///
    /// # Panics
    /// Outside a `LocalSet`.
    pub async fn connect(router: Rc<Router>) -> Option<Self> {
        // One question that asks for nobody: a wired module person answers with an empty page, no link refuses the kind.
        let probe = Self::page_of(&router, KIND_FACTS, "facts:".to_owned()).await;
        probe.ok()?;
        let (asks, mut heard) = mpsc::channel::<Read>(16);
        tokio::task::spawn_local(async move {
            while let Some(read) = heard.recv().await {
                let page = Self::page_of(&router, read.kind, read.scope).await;
                let _ = read.reply.send(page);
            }
        });
        Some(Self { asks })
    }

    async fn page_of(router: &Router, kind: &str, scope: String) -> Result<Page, RouteDown> {
        let mut query = PageQuery::default();
        FORM_RECORD.clone_into(&mut query.form);
        query.scope = scope;
        query.limit = 1;
        let kind = KindName::parse(kind).map_err(|_| RouteDown)?;
        router.page(&kind, query).await.map_err(|_| RouteDown)
    }

    async fn read(&self, kind: &'static str, scope: String) -> Result<Page, RouteDown> {
        let (reply, answer) = oneshot::channel();
        let read = Read { kind, scope, reply };
        self.asks.send(read).await.map_err(|_| RouteDown)?;
        answer.await.map_err(|_| RouteDown)?
    }
}

#[async_trait]
impl PersonRoute for LinkedRoute {
    async fn name_of(&self, account: &Reference) -> Result<Option<String>, RouteDown> {
        let page = self.read(KIND_PERSON, account.canonical()).await?;
        Ok(name_in(&page, account))
    }

    async fn facts_of(&self, account: &Reference) -> Result<Option<PersonFactsAnswer>, RouteDown> {
        let page = self.read(KIND_FACTS, facts_id(account)).await?;
        facts_in(&page, account)
    }
}
