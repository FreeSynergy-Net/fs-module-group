//! `LocalGroups`: the local provider of the contract `groups` (stage 1: `GroupRecords` and `GroupMemberships`), its struct
//! and how it opens.
//!
//! Pattern: Repository (one provider over a small typed store; the trait impls are in `provider_*.rs`, one line per
//! method, the work is in `ops_*` and `query*`). `actor` is the asking person ("me" of the module person); the port
//! `PersonDirectory` (module person) tells whether a person exists, it is the only thing asked of people, and a name
//! is never stored: the display name is read from the port when a list is shown.

use std::sync::{Arc, PoisonError, RwLock};

use fs_group_directory::groups::shared::PersonRef;
use fs_group_directory::groups::{PersonDirectory, Result};
pub use fs_objects::v5::Clock;

use crate::store::Store;

/// The local provider: the typed v5 tables of one store file; `actor` is the asking person.
pub struct LocalGroups {
    pub(crate) store: Store,
    pub(crate) actor: RwLock<PersonRef>,
    pub(crate) clock: Clock,
    pub(crate) people: Option<Arc<dyn PersonDirectory>>,
}

impl LocalGroups {
    /// Open the store at `path` (`:memory:` is volatile) and register the `group_` domain. Without a people port nobody
    /// can be added as a member (`Unavailable(People)`); see [`LocalGroups::with_people`].
    ///
    /// # Errors
    /// `Storage` when the engine cannot open the file or a step fails.
    pub async fn open(path: &str, actor: PersonRef, clock: Clock) -> Result<Self> {
        let store = Store::open(path, clock.now()).await?;
        Ok(Self {
            store,
            actor: RwLock::new(actor),
            clock,
            people: None,
        })
    }

    /// Set the port to the module person (builder style).
    #[must_use]
    pub fn with_people(mut self, people: Arc<dyn PersonDirectory>) -> Self {
        self.people = Some(people);
        self
    }

    /// The acting person.
    #[must_use]
    pub fn actor(&self) -> PersonRef {
        self.actor
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Say who asks from now on. The service is one process per person and sets this once after its own login check;
    /// the conformance rules use it to ask as another person. Not a way around a right: every call checks the rights of
    /// whoever is set.
    pub fn act_as(&self, who: PersonRef) {
        *self.actor.write().unwrap_or_else(PoisonError::into_inner) = who;
    }

    /// The store (the tests look at the rows).
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }
}
