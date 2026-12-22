//! `LocalGroups`: the local provider of the contract `groups` (stage 1: `GroupRecords` and `GroupMemberships`), its struct
//! and how it opens.
//!
//! Pattern: Repository (one provider over a small typed store; the trait impls are in `provider_*.rs`, one line per
//! method, the work is in `ops_*` and `query*`). `actor` is the asking person ("me" of the module person); the port
//! `PersonDirectory` (module person) tells whether a person exists, it is the only thing asked of people, and a name
//! is never stored: the display name is read from the port when a list is shown. A service asks every request through
//! [`LocalGroups::as_actor`] (a handle of its own: same store, own actor), never through a shared actor (`act_as` is the seat of the
//! conformance rules).

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{PersonFacts, Result, RoleBook};
use fs_kernel_person_directory::PersonLookup;
use fs_lib_group_nesting::DepthLimit;
pub use fs_objects::v5::Clock;

use crate::keeper::IndexKeeper;
use crate::store::Store;

/// The local provider: the typed v5 tables of one store file; `actor` is the asking person.
pub struct LocalGroups {
    pub(crate) store: Arc<Store>,
    pub(crate) actor: RwLock<PersonRef>,
    pub(crate) clock: Clock,
    pub(crate) people: Option<Arc<dyn PersonLookup>>,
    pub(crate) facts: Arc<dyn PersonFacts>,
    pub(crate) roles: Arc<dyn RoleBook>,
    pub(crate) depth: DepthLimit,
    pub(crate) invitation_lifetime: Option<Duration>,
}

impl LocalGroups {
    /// Open the store at `path` (`:memory:` is volatile) and register the `group_` domain. `facts` says who is a human: an answer
    /// other than "human" (an AI, unknown, or the port failing) means "may not" (no approval, no sensitive group seen, no joining). Without a people port nobody
    /// can be added as a member (`Unavailable(People)`); see [`LocalGroups::with_people`]. `roles` is the role book of the module
    /// person (the consumed port `RoleBook`): it says which roles exist and which of them are admin roles, and a group in which an admin
    /// role is held is not seen by an AI (the book is asked only for a non-human asker).
    ///
    /// # Errors
    /// `Storage` when the engine cannot open the file or a step fails.
    pub async fn open(
        path: &str,
        actor: PersonRef,
        clock: Clock,
        facts: Arc<dyn PersonFacts>,
        roles: Arc<dyn RoleBook>,
    ) -> Result<Self> {
        let store = Arc::new(Store::open(path, clock.now()).await?);
        let keeper = Arc::new(IndexKeeper::new(roles.clone(), DepthLimit::default()));
        store.keep(Arc::clone(&keeper));
        keeper.refresh(&store).await;
        Ok(Self {
            store,
            actor: RwLock::new(actor),
            clock,
            people: None,
            facts,
            roles,
            depth: DepthLimit::default(),
            invitation_lifetime: None,
        })
    }

    /// Set the port to the module person (builder style).
    #[must_use]
    pub fn with_people(mut self, people: Arc<dyn PersonLookup>) -> Self {
        self.people = Some(people);
        self
    }

    /// Set the longest chain of nesting arcs (the value of the active profile). It can only be lowered: the rule crate cuts
    /// a value above its ceiling.
    #[must_use]
    pub fn with_depth_limit(mut self, arcs: u32) -> Self {
        self.depth = DepthLimit::new(arcs);
        if let Some(keeper) = self.store.keeper() {
            keeper.set_depth(self.depth);
        }
        self
    }

    /// Set how long an invitation lives when its sender names no end (the value of the active profile). Without it such an
    /// invitation does not run out, as the contract says.
    #[must_use]
    pub fn with_invitation_lifetime(mut self, lifetime: Duration) -> Self {
        self.invitation_lifetime = Some(lifetime);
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

    /// Say who asks from now on, for EVERY user of this value. This is the seat of the conformance rules (they ask as another
    /// person through one shared provider); a service never calls it: it takes [`LocalGroups::as_actor`] per request. Not a way around a right: every call checks the rights of
    /// whoever is set.
    pub fn act_as(&self, who: PersonRef) {
        *self.actor.write().unwrap_or_else(PoisonError::into_inner) = who;
    }

    /// The same store and clock and people port, asked by `who`: a handle of its OWN (the service makes one per request).
    /// Nobody else sees the actor of this handle, so two requests of different persons can never meet in one `actor`
    /// (the race of a shared `act_as`). Cheap: one `Arc` clone and the person.
    #[must_use]
    pub fn as_actor(&self, who: PersonRef) -> Self {
        Self {
            store: Arc::clone(&self.store),
            actor: RwLock::new(who),
            clock: self.clock.clone(),
            people: self.people.clone(),
            facts: self.facts.clone(),
            roles: self.roles.clone(),
            depth: self.depth,
            invitation_lifetime: self.invitation_lifetime,
        }
    }

    /// The rights rule of the group kinds over the index this provider keeps current (one per store).
    #[must_use]
    pub fn rights(&self) -> crate::rights::GroupRights {
        crate::rights::GroupRights::new(self.store.keeper().map_or_else(
            || Arc::new(RwLock::new(crate::index::GroupIndex::cold())),
            |k| k.index(),
        ))
    }

    /// The store (only `Store::open` is public: every read and write of rows is `pub(crate)`, see `tests/public_surface.rs`).
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }
}
