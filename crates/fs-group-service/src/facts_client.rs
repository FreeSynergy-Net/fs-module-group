//! What the module person knows about a person: the human mark and the supervised mark, read when asked (never stored here).
//!
//! Pattern: Adapter – `PersonFactsClient` is the port `PersonFacts` (contract `groups`) over a [`PersonRoute`] to the module person
//! (the read command `person.facts` of its service, or the record of the kind `PersonFacts` on the read link of a linked program). The answer is
//! the typed `PersonFactsAnswer` of `fs-kernel-person-directory` (agent and supervised are the decision `Answer`: yes | no | open); the one
//! place that reads its wire form is `facts_wire::from_text` of `fs-kernel-person-directory`, and nothing above sees text.
//! FAIL CLOSED: an answer that does not decode, a line that is down, a missing person or any refusal is `Ok(None)` for BOTH
//! questions (unreadable, never `Some(false)`); the store reads `None` as "may not". Limits, said honestly: the mark protects only
//! against honest AIs (ADR 0054; whoever attacks does not mark itself), and `supervised` is always `open` until the module
//! person has the supervised mark (card AK-7, ADR 0095 point 14). Deviation: the line is opened per question on a thread of its
//! own (see `route_socket`).

use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{PersonFacts, Result};
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_person_directory::PersonFactsAnswer;

use crate::person_route::PersonRoute;

/// The read command of the module person `person.facts`. NOT sent by the shipped binary (the person module refuses it on sockets): only the
/// linked route (in process, never a socket) and the test-only `SocketRoute` use it.
pub const COMMAND_FACTS: &str = "person.facts";

/// `yes` is `Some(true)`, `no` is `Some(false)`, `open` (not known) is `None`.
const fn as_option(answer: Answer) -> Option<bool> {
    match answer {
        Answer::Yes => Some(true),
        Answer::No => Some(false),
        Answer::Open => None,
    }
}

/// The facts about people, asked from the module person over a route.
pub struct PersonFactsClient {
    route: Arc<dyn PersonRoute>,
}

impl PersonFactsClient {
    /// The facts over `route`. `person.facts` is asked only by a route that says so: the linked route (in process, never a socket) or the
    /// socket route in a test; the shipped binary uses the narrow `NamesRoute` (see `socket_ports`).
    #[must_use]
    pub fn over(route: Arc<dyn PersonRoute>) -> Self {
        Self { route }
    }

    /// The facts of `person`; `None` where the route is down or the module person does not know her (unreadable, never `No`).
    async fn facts(&self, person: &PersonRef) -> Option<PersonFactsAnswer> {
        self.route.facts_of(&person.id).await.ok().flatten()
    }
}

#[async_trait]
impl PersonFacts for PersonFactsClient {
    async fn is_agent(&self, person: &PersonRef) -> Result<Option<bool>> {
        Ok(self.facts(person).await.and_then(|f| as_option(f.agent())))
    }

    async fn is_supervised(&self, person: &PersonRef) -> Result<Option<bool>> {
        Ok(self
            .facts(person)
            .await
            .and_then(|f| as_option(f.supervised())))
    }
}
