//! The route over the SOCKET of the service of the module person (kept for tests and the facts wire; the shipped binary uses `NamesRoute`, never this route, so it never sends `person.facts`).
//!
//! Pattern: Adapter (`PersonRoute` over the capnp `FormSource` of the service): the name is the page of the type `Person`
//! (`single-record@1.3.0`, the scope is the account), the facts are the read command `person.facts` (the person ref as the
//! record). Both answers are checked at this edge: a service that does not echo the type `Person`, a record of another id and
//! every refusal are [`RouteDown`] / unknown, never a default. Deviation: the capnp client is bound to one thread and the port is
//! `Send + Sync`, so every question runs on a thread and runtime of its own (`ask_blocking`); a group has human-sized member lists.

use async_trait::async_trait;
use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::{Page, RecordView, Value};
use fs_kernel_types::{BasicValue as _, Reference};

use crate::facts_client::COMMAND_FACTS;
use crate::person_place::{PersonPlace, ask_blocking};
use crate::person_route::{FORM_RECORD, KIND_PERSON, PersonRoute, RouteDown, name_in};
use fs_kernel_person_directory::{PersonFactsAnswer, facts_wire};

/// The service of the module person at `place`, asked over its socket.
pub struct SocketRoute {
    place: PersonPlace,
}

impl SocketRoute {
    /// The route over the service at `place`.
    #[must_use]
    pub fn new(place: PersonPlace) -> Self {
        Self { place }
    }

    /// The page of the person record of `id`, as the service answered it.
    async fn page(&self, id: &str) -> Result<Page, String> {
        let single = self.place.connect().await?;
        let mut request = single.connection.client.page_request();
        {
            let mut p = request.get();
            p.set_type(KIND_PERSON);
            p.set_form(FORM_RECORD);
            p.set_scope(id);
            p.set_limit(1);
            let _: cursor::Builder<'_> = p.init_cursor();
        }
        let answer = request.send().promise.await.map_err(|e| e.to_string())?;
        let answer = answer.get().map_err(|e| e.to_string())?;
        // a service that ignored the type may answer another type's records: never taken
        let echoed = answer.get_type().map_err(|e| e.to_string())?;
        if echoed.to_str().map_err(|e| e.to_string())? != KIND_PERSON {
            return Err("the person service did not answer for the type Person".to_owned());
        }
        let wire = answer.get_page().map_err(|e| e.to_string())?;
        let mut page = Page::default();
        for record in wire.get_records().map_err(|e| e.to_string())? {
            let mut view = RecordView::default();
            let text = |t: capnp::Result<capnp::text::Reader<'_>>| {
                t.map_err(|e| e.to_string())
                    .and_then(|t| t.to_str().map(str::to_owned).map_err(|e| e.to_string()))
            };
            view.id = text(record.get_id())?;
            for value in record.get_values().map_err(|e| e.to_string())? {
                view.values.push(Value::new(
                    &text(value.get_path())?,
                    &text(value.get_text())?,
                ));
            }
            page.records.push(view);
        }
        Ok(page)
    }

    /// The text a read command answered over a line that is up; `None` for every refusal or a failed answer.
    pub(crate) async fn invoke_text(
        client: &form_source::Client,
        command: &str,
        id: &str,
        args: &[(&str, &str)],
    ) -> Option<String> {
        let mut request = client.invoke_request();
        {
            let mut p = request.get();
            p.set_command(command);
            p.set_record(id);
            let mut list = p.init_args(u32::try_from(args.len()).ok()?);
            for (i, (key, value)) in (0_u32..).zip(args) {
                let mut arg = list.reborrow().get(i);
                arg.set_path(key);
                arg.set_text(value);
            }
        }
        let answer = request.send().promise.await.ok()?;
        let answer = answer.get().ok()?;
        if answer.get_failed() {
            return None;
        }
        let text = answer.get_result().ok()?.get_text().ok()?;
        Some(text.to_str().ok()?.to_owned())
    }

    /// The facts of `id` over a line that is up; `None` for every refusal or answer that does not parse.
    pub(crate) async fn read_facts(
        client: &form_source::Client,
        id: &str,
    ) -> Option<PersonFactsAnswer> {
        Self::invoke_text(client, COMMAND_FACTS, id, &[])
            .await
            .and_then(|text| facts_wire::from_text(&text).ok())
    }

    async fn facts(&self, id: &str) -> Result<Option<PersonFactsAnswer>, String> {
        let single = self.place.connect().await?;
        Ok(Self::read_facts(&single.connection.client, id).await)
    }
}

#[async_trait]
impl PersonRoute for SocketRoute {
    async fn name_of(&self, account: &Reference) -> Result<Option<String>, RouteDown> {
        let (route, id) = (Self::new(self.place.clone()), account.canonical());
        let reference = account.clone();
        let found =
            tokio::task::spawn_blocking(move || ask_blocking(|| async { route.page(&id).await }))
                .await;
        match found {
            Ok(Ok(page)) => Ok(name_in(&page, &reference)),
            _ => Err(RouteDown),
        }
    }

    async fn facts_of(&self, account: &Reference) -> Result<Option<PersonFactsAnswer>, RouteDown> {
        let (route, id) = (Self::new(self.place.clone()), account.canonical());
        let found = tokio::task::spawn_blocking(move || {
            ask_blocking(|| async move { route.facts(&id).await })
        })
        .await;
        match found {
            Ok(Ok(facts)) => Ok(facts),
            _ => Err(RouteDown),
        }
    }
}
