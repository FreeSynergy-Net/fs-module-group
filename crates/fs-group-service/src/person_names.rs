//! The display name of a person, read from the module person when a row is shown (never stored).
//!
//! Pattern: Proxy + Adapter – `PersonNames` is the port `PersonDirectory` (contract `groups`) of this module over the SERVICE of
//! the module person: it asks the PERSON route of that service (the form `single-record@1.3.0` of the type `Person`, the record
//! `people.get` reads) with the id of the ACCOUNT as scope and takes the `name` of the record. The reference of a member IS the
//! account, the same one `person.facts` is asked about; a profile id is no person there and is unknown. A module asks another
//! module through its contract (it gets or starts its one service), it never reads its store. FAIL CLOSED: a service that does
//! not echo the type `Person`, a record of another id, a person without a name and every error are "unknown" / unavailable,
//! never a default name. Only `display` is answered; `find_by_address` and `propose` belong to the module person (not stage 1): they say
//! `Unavailable(People)`. Deviation: the capnp client is bound to one thread, the port is `Send + Sync`, so every question runs on a
//! thread and runtime of its own (as `PersonServiceOwner` does); a group has human-sized member lists.

use async_trait::async_trait;
use fs_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_group_directory::groups::{Error, PersonDirectory, Result, Unreachable};
use fs_interfaces::common_capnp::cursor;

use crate::person_place::{PersonPlace, ask_blocking};

/// The form of one person (`catalog/forms.json` of the module person declares it as `1.3.0`, under the type `Person`); its scope is
/// the id of the account.
const FORM_PERSON: &str = "single-record@1.3.0";
/// The type of the source: the persons of the module person (never its profiles).
const TYPE_PERSON: &str = "Person";
/// The path of the name in the record of a person.
const PATH_NAME: &str = "name";

/// The names of people, asked from the service of the module person.
pub struct PersonNames {
    place: PersonPlace,
}

impl PersonNames {
    /// The names over the service at `place`.
    #[must_use]
    pub fn new(place: PersonPlace) -> Self {
        Self { place }
    }

    async fn ask(&self, id: &str) -> std::result::Result<Option<String>, String> {
        let single = self.place.connect().await?;
        let mut request = single.connection.client.page_request();
        {
            let mut p = request.get();
            p.set_type(TYPE_PERSON);
            p.set_form(FORM_PERSON);
            p.set_scope(id);
            p.set_limit(1);
            let _: cursor::Builder<'_> = p.init_cursor();
        }
        let answer = request.send().promise.await.map_err(|e| e.to_string())?;
        let answer = answer.get().map_err(|e| e.to_string())?;
        // a service that ignored the type may answer another type's records: never taken
        let echoed = answer.get_type().map_err(|e| e.to_string())?;
        if echoed.to_str().map_err(|e| e.to_string())? != TYPE_PERSON {
            return Err("the person service did not answer for the type Person".to_owned());
        }
        let page = answer.get_page().map_err(|e| e.to_string())?;
        for record in page.get_records().map_err(|e| e.to_string())? {
            // the record must be the account asked for, nothing else
            let record_id = record.get_id().map_err(|e| e.to_string())?;
            if record_id.to_str().map_err(|e| e.to_string())? != id {
                return Ok(None);
            }
            for value in record.get_values().map_err(|e| e.to_string())? {
                let path = value.get_path().map_err(|e| e.to_string())?;
                if path.to_str().is_ok_and(|p| p == PATH_NAME) {
                    let text = value.get_text().map_err(|e| e.to_string())?;
                    return Ok(text
                        .to_str()
                        .ok()
                        .filter(|n| !n.trim().is_empty())
                        .map(str::to_owned));
                }
            }
        }
        Ok(None)
    }
}

#[async_trait]
impl PersonDirectory for PersonNames {
    async fn find_by_address(&self, _uri: &str) -> Result<Option<PersonRef>> {
        Err(Error::Unavailable(Unreachable::People))
    }

    async fn propose(&self, _display_hint: &str, _uri: &str) -> Result<PersonRef> {
        Err(Error::Unavailable(Unreachable::People))
    }

    /// The name of the person (the account); `None` where the module person does not know it or gives it no name. The address is not part of the label: `None`.
    async fn display(&self, person: &PersonRef) -> Result<Option<(String, Option<String>)>> {
        let id = person.id.canonical();
        let names = Self::new(self.place.clone());
        let found = tokio::task::spawn_blocking(move || ask_blocking(|| names.ask(&id))).await;
        match found {
            Ok(Ok(name)) => Ok(name.map(|n| (n, None))),
            _ => Err(Error::Unavailable(Unreachable::People)),
        }
    }
}

/// The names source over the service of the module person at `place`.
#[must_use]
pub fn person_names(place: &PersonPlace) -> std::sync::Arc<dyn PersonDirectory> {
    std::sync::Arc::new(PersonNames::new(place.clone()))
}
