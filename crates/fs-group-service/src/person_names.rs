//! The display name of a person, read from the module person when a row is shown (never stored).
//!
//! Pattern: Proxy + Adapter – `PersonNames` is the port `PersonDirectory` (contract `groups`) of this module over a
//! [`PersonRoute`] to the module person (its socket, or the read link of a linked program): it asks the record of the type
//! `Person` with the id of the ACCOUNT as scope and takes the `name` of the record. The reference of a member IS the account, the
//! same one `person.facts` is asked about; a profile id is no person there and is unknown. A module asks another module through
//! its contract, it never reads its store. FAIL CLOSED: a route that is down, a record of another id, a person without a name
//! and every error are "unknown" / unavailable, never a default name. Only `display` is answered; `find_by_address` and
//! `propose` belong to the module person (not stage 1): they say `Unavailable(People)`. The name is shown to the asker of the
//! row and never stored or passed on (card C-4). Deviation: none.

use std::sync::Arc;

use async_trait::async_trait;
use fs_group_directory::groups::shared::PersonRef;
use fs_group_directory::groups::{Error, PersonDirectory, Result, Unreachable};

#[cfg(feature = "service")]
use crate::person_place::PersonPlace;
use crate::person_route::PersonRoute;
#[cfg(feature = "service")]
use crate::route_socket::SocketRoute;

/// The names of people, asked from the module person over a route.
pub struct PersonNames {
    route: Arc<dyn PersonRoute>,
}

impl PersonNames {
    /// The names over the service at `place` (its socket).
    #[cfg(feature = "service")]
    #[must_use]
    pub fn new(place: PersonPlace) -> Self {
        Self::over(Arc::new(SocketRoute::new(place)))
    }

    /// The names over `route`.
    #[must_use]
    pub fn over(route: Arc<dyn PersonRoute>) -> Self {
        Self { route }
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
        match self.route.name_of(&person.id).await {
            Ok(name) => Ok(name.map(|n| (n, None))),
            Err(_) => Err(Error::Unavailable(Unreachable::People)),
        }
    }
}

/// The names source over the service of the module person at `place`.
#[cfg(feature = "service")]
#[must_use]
pub fn person_names(place: &PersonPlace) -> Arc<dyn PersonDirectory> {
    Arc::new(PersonNames::new(place.clone()))
}
