//! `LocalGroups`: the local provider of the contract `groups` (stage 1: `GroupRecords`), its struct and how it opens.
//!
//! Pattern: Repository (one provider over a small typed store; the trait impls are in `provider_*.rs`, one line per
//! method, the work is in `ops_*` and `query`). `actor` is the asking person ("me" of the module person).

use fs_group_directory::groups::Result;
use fs_group_directory::groups::shared::PersonRef;
pub use fs_objects::v5::Clock;

use crate::store::Store;

/// The local provider: the typed v5 tables of one store file; `actor` is the asking person.
pub struct LocalGroups {
    pub(crate) store: Store,
    pub(crate) actor: PersonRef,
    pub(crate) clock: Clock,
}

impl LocalGroups {
    /// Open the store at `path` (`:memory:` is volatile) and register the `group_` domain.
    ///
    /// # Errors
    /// `Storage` when the engine cannot open the file or a step fails.
    pub async fn open(path: &str, actor: PersonRef, clock: Clock) -> Result<Self> {
        let store = Store::open(path, clock.now()).await?;
        Ok(Self {
            store,
            actor,
            clock,
        })
    }

    /// The acting person.
    #[must_use]
    pub fn actor(&self) -> &PersonRef {
        &self.actor
    }

    /// The store (the tests look at the rows).
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }
}
