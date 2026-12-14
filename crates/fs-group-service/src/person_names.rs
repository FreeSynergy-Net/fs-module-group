//! The display name of a person, read from the module person when a row is shown (never stored).
//!
//! Pattern: Proxy + Adapter – `PersonNames` is the role `PersonLookup` (`fs-kernel-person-directory`) of this module over a
//! [`PersonRoute`] to the module person (its socket, or the read link of a linked program): it asks the record of the type
//! `Person` with the id of the ACCOUNT as scope and takes the `name` of the record. The reference of a member IS the account, the
//! same one the person module keys its records by; a profile id is no person there and is unknown. A module asks another module through
//! its contract, it never reads its store. FAIL CLOSED: a route that is down, a record of another id, a person without a name
//! and every error are "unknown" / unavailable, never a default name. Only `display` is answered; `find_by_address` and
//! `propose` belong to the module person (not stage 1): they say `Unavailable`. The name is shown to the asker of the
//! row and never stored or passed on (card C-4). Deviation: none.

use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_person_directory::{
    AddressMatch, ContactAddress, DisplayExcerpt, Error, PersonLookup, PersonRef, ProposeEntry,
    Result, Unreachable,
};

use crate::person_route::PersonRoute;

/// The names of people, asked from the module person over a route.
pub struct PersonNames {
    route: Arc<dyn PersonRoute>,
}

impl PersonNames {
    /// The names over `route`.
    #[must_use]
    pub fn over(route: Arc<dyn PersonRoute>) -> Self {
        Self { route }
    }
}

#[async_trait]
impl PersonLookup for PersonNames {
    async fn find_by_address(&self, _address: &ContactAddress) -> Result<AddressMatch> {
        Err(Error::Unavailable(Unreachable::NotRunning))
    }

    async fn propose(&self, _entry: &ProposeEntry) -> Result<PersonRef> {
        Err(Error::Unavailable(Unreachable::NotRunning))
    }

    /// The name of the person (the account); `None` where the module person does not know it or gives it no name. The address is not part of the label: no second line.
    async fn display(&self, person: &PersonRef) -> Result<Option<DisplayExcerpt>> {
        match self.route.name_of(&person.id).await {
            Ok(name) => Ok(name.map(|n| DisplayExcerpt::new(&n, None))),
            Err(_) => Err(Error::Unavailable(Unreachable::NotRunning)),
        }
    }
}
