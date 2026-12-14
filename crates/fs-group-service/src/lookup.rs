//! The people as the consumer role `PersonLookup` (`fs-person-directory`), over the port `PersonDirectory` of the contract `groups`.
//!
//! Pattern: Adapter (Strangler Fig) – this module asks people ONLY through `PersonLookup` (find an address, propose, show a person;
//! several holders of one address are `Ambiguous` and nothing is picked). The contract `groups` of 0.6.x still offers its own
//! stand-in port `PersonDirectory` (the module person, the fakes and `fs-group` speak it); this adapter is the one place that
//! turns it into the role. It goes when the contract's port extends `PersonLookup` (0.7.0). FAIL CLOSED: an error of the port is
//! `Unavailable` (nothing is made up). Deviation: the port knows no second holder of an address, so this adapter never says
//! `Ambiguous`; a provider that is a `PersonLookup` itself does.

use std::sync::Arc;

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{Error as PortError, PersonDirectory, Unreachable as PortDown};
use fs_kernel_person_directory::{
    AddressMatch, ContactAddress, DisplayExcerpt, EntryState, Error, PersonLookup, PersonView,
    ProposeEntry, Result, Revision, Unreachable,
};

/// The port `PersonDirectory` seen as the role `PersonLookup`.
pub(crate) struct NamesAsLookup(Arc<dyn PersonDirectory>);

impl NamesAsLookup {
    /// The role over `names`.
    pub(crate) fn over(names: Arc<dyn PersonDirectory>) -> Self {
        Self(names)
    }
}

/// An error of the port as the error of the role: no name is shown, nothing is made up.
fn down(e: &PortError) -> Error {
    match e {
        PortError::Unavailable(PortDown::People) => Error::Unavailable(Unreachable::NotRunning),
        _ => Error::Unavailable(Unreachable::Storage),
    }
}

#[async_trait]
impl PersonLookup for NamesAsLookup {
    async fn find_by_address(&self, address: &ContactAddress) -> Result<AddressMatch> {
        let found = self
            .0
            .find_by_address(&address.canonical())
            .await
            .map_err(|e| down(&e))?;
        Ok(AddressMatch::from_persons(found.into_iter().collect()))
    }

    async fn propose(&self, entry: &ProposeEntry) -> Result<PersonRef> {
        let uri = entry.address.as_ref().map(ContactAddress::canonical);
        // The port wants an address; an entry without one is the one thing it cannot take.
        let uri = uri.ok_or_else(|| Error::Invalid(Vec::new()))?;
        self.0
            .propose(&entry.display_hint, &uri)
            .await
            .map_err(|e| down(&e))
    }

    async fn display(&self, person: &PersonRef) -> Result<Option<DisplayExcerpt>> {
        let shown = self.0.display(person).await.map_err(|e| down(&e))?;
        Ok(shown.map(|(name, line)| {
            let view = PersonView {
                person: person.clone(),
                sort_key: name.to_lowercase(),
                display: name,
                address: line.and_then(|l| ContactAddress::parse(&l).ok()),
                state: EntryState::Confirmed,
                ai: false,
                describes: None,
                avatar: None,
                rev: Revision(0),
            };
            DisplayExcerpt::of_view(&view)
        }))
    }
}
