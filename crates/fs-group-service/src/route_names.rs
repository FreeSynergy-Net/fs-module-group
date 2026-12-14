//! The NARROW route over the SOCKET of the module person: display names and the human/AI mark ONLY.
//!
//! Pattern: Adapter (`PersonRoute` over the commands `people.names.get` of the person service) and Strategy (a third route beside
//! [`SocketRoute`](crate::route_socket::SocketRoute) and `LinkedRoute`, for the installed setup where the starter runs each module
//! as its own process and the person's `person.facts` is not served on sockets). One question per call gives both the name and
//! the mark; `supervised` is NEVER asked or read: [`Facts::supervised`] is always `Unknown`. FAIL CLOSED: a down line, a refusal,
//! an answer for another person or one that does not parse is [`RouteDown`] / `Open`, never a human. The caller is a read-only
//! seat without a run (this module only reads); nothing is cached, the answer lives for the page it is shown on. Deviation: as
//! `SocketRoute`, every question runs on a thread and runtime of its own (`ask_blocking`).

use async_trait::async_trait;
use fs_kernel_interfaces::object::Answer;
use fs_types::{BasicValue as _, Reference};

use crate::person_facts::{Fact, Facts};
use crate::person_names_wire::{COMMAND_NAMES_GET, PersonNamesAnswer};
use crate::person_place::{PersonPlace, ask_blocking};
use crate::person_route::{PersonRoute, RouteDown};
use crate::route_socket::SocketRoute;

/// The module person at `place`, asked for names and the human/AI mark over its socket.
pub struct NamesRoute {
    place: PersonPlace,
}

/// The wire name of the one param of `people.names.get`: the person reference.
const PARAM_REF: &str = "ref";

impl NamesRoute {
    /// The route over the service at `place`.
    #[must_use]
    pub fn new(place: PersonPlace) -> Self {
        Self { place }
    }

    /// The answer for `account`: `Ok(None)` where the person service does not know her (a refusal), `Err` where it cannot be asked.
    async fn answer(
        place: PersonPlace,
        account: Reference,
    ) -> Result<Option<PersonNamesAnswer>, String> {
        let single = place.connect().await?;
        let id = account.canonical();
        let text = SocketRoute::invoke_text(
            &single.connection.client,
            COMMAND_NAMES_GET,
            "",
            &[(PARAM_REF, &id)],
        )
        .await;
        Ok(text.and_then(|t| PersonNamesAnswer::parse(&t, &account)))
    }

    async fn asked(&self, account: &Reference) -> Result<Option<PersonNamesAnswer>, RouteDown> {
        let (place, account) = (self.place.clone(), account.clone());
        let found = tokio::task::spawn_blocking(move || {
            ask_blocking(|| async move { Self::answer(place, account).await })
        })
        .await;
        match found {
            Ok(Ok(answer)) => Ok(answer),
            _ => Err(RouteDown),
        }
    }
}

/// The mark as the closed fact of the port: only a clear `Yes` / `No` is a fact, `Open` is unknown.
fn fact_of(agent: Answer) -> Fact {
    match agent {
        Answer::Yes => Fact::Yes,
        Answer::No => Fact::No,
        Answer::Open => Fact::Unknown,
    }
}

#[async_trait]
impl PersonRoute for NamesRoute {
    async fn name_of(&self, account: &Reference) -> Result<Option<String>, RouteDown> {
        Ok(self.asked(account).await?.map(|a| a.name.text().to_owned()))
    }

    async fn facts_of(&self, account: &Reference) -> Result<Option<Facts>, RouteDown> {
        Ok(self.asked(account).await?.map(|a| Facts {
            agent: fact_of(a.agent),
            supervised: Fact::Unknown,
        }))
    }
}
