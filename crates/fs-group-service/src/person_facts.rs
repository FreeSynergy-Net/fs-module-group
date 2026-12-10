//! What the module person knows about a person: the human mark and the supervised mark, read when asked (never stored here).
//!
//! Pattern: Adapter – `PersonFactsClient` is the port `PersonFacts` (contract `groups`) over the READ command `person.facts` of the
//! service of the module person (`FormSource.invoke`, the person ref as the record, as `person.update` takes it). The answer is
//! parsed ONCE at this edge into the closed object [`Facts`] (`Fact` = yes | no | unknown); nothing above sees text.
//! FAIL CLOSED: an answer that does not parse, a line that is down, a missing person or any refusal is `Ok(None)` for BOTH
//! questions (unreadable, never `Some(false)`); the store reads `None` as "may not". Limits, said honestly: the mark protects only
//! against honest AIs (ADR 0054; whoever attacks does not mark itself), and `supervised` is always `unknown` until the module
//! person has the supervised mark (card AK-7, ADR 0095 point 14). Deviation: the line is opened per question on a thread of its
//! own (see `person_place`); the wire text is `agent=<fact> supervised=<fact>`.

use std::str::FromStr;

use async_trait::async_trait;
use fs_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_group_directory::groups::{PersonFacts, Result};
use fs_interfaces::formsource_capnp::form_source;

use crate::person_place::{PersonPlace, ask_blocking};

/// The read command of the module person this adapter asks.
pub const COMMAND_FACTS: &str = "person.facts";

/// One fact of the answer: closed on the wire (not a bool, not an option).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    /// The module person says it is so.
    Yes,
    /// The module person says it is not so.
    No,
    /// The module person does not know, or cannot say (never read as `No`).
    Unknown,
}

impl Fact {
    /// `yes` is `Some(true)`, `no` is `Some(false)`, `unknown` is `None`.
    #[must_use]
    pub const fn as_option(self) -> Option<bool> {
        match self {
            Self::Yes => Some(true),
            Self::No => Some(false),
            Self::Unknown => None,
        }
    }
}

impl FromStr for Fact {
    type Err = ();

    fn from_str(word: &str) -> std::result::Result<Self, ()> {
        match word {
            "yes" => Ok(Self::Yes),
            "no" => Ok(Self::No),
            "unknown" => Ok(Self::Unknown),
            _ => Err(()),
        }
    }
}

/// The closed answer of `person.facts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Whether the person is an agent (an AI); the mark is set by a human only.
    pub agent: Fact,
    /// Whether the account is supervised; always `unknown` until the module person has the mark (card AK-7).
    pub supervised: Fact,
}

impl FromStr for Facts {
    type Err = ();

    /// `agent=<fact> supervised=<fact>`, each once, nothing else.
    fn from_str(text: &str) -> std::result::Result<Self, ()> {
        let (mut agent, mut supervised) = (None, None);
        for word in text.split_whitespace() {
            let (key, value) = word.split_once('=').ok_or(())?;
            let slot = match key {
                "agent" => &mut agent,
                "supervised" => &mut supervised,
                _ => return Err(()),
            };
            if slot.replace(value.parse::<Fact>()?).is_some() {
                return Err(());
            }
        }
        Ok(Self {
            agent: agent.ok_or(())?,
            supervised: supervised.ok_or(())?,
        })
    }
}

/// The facts about people, asked from the service of the module person.
pub struct PersonFactsClient {
    place: PersonPlace,
}

impl PersonFactsClient {
    /// The facts over the service at `place`.
    #[must_use]
    pub fn new(place: PersonPlace) -> Self {
        Self { place }
    }

    /// The facts of `id` over a line that is up; `None` for every refusal or answer that does not parse.
    pub(crate) async fn read(client: &form_source::Client, id: &str) -> Option<Facts> {
        let mut request = client.invoke_request();
        {
            let mut p = request.get();
            p.set_command(COMMAND_FACTS);
            p.set_record(id);
            let _ = p.init_args(0);
        }
        let answer = request.send().promise.await.ok()?;
        let answer = answer.get().ok()?;
        if answer.get_failed() {
            return None;
        }
        let text = answer.get_result().ok()?.get_text().ok()?;
        text.to_str().ok()?.parse().ok()
    }

    async fn ask(&self, id: String) -> Option<Facts> {
        let single = self.place.connect().await.ok()?;
        Self::read(&single.connection.client, &id).await
    }

    async fn facts(&self, person: &PersonRef) -> Option<Facts> {
        let id = person.id.canonical();
        let me = Self::new(self.place.clone());
        tokio::task::spawn_blocking(move || {
            ask_blocking(|| async { Ok(me.ask(id).await) })
                .ok()
                .flatten()
        })
        .await
        .ok()
        .flatten()
    }
}

#[async_trait]
impl PersonFacts for PersonFactsClient {
    async fn is_agent(&self, person: &PersonRef) -> Result<Option<bool>> {
        Ok(self.facts(person).await.and_then(|f| f.agent.as_option()))
    }

    async fn is_supervised(&self, person: &PersonRef) -> Result<Option<bool>> {
        Ok(self
            .facts(person)
            .await
            .and_then(|f| f.supervised.as_option()))
    }
}
