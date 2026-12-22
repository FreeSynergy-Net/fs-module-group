//! `IndexKeeper`: the ONE writer's hand on the `GroupIndex`: after every committed unit of work it rebuilds the snapshot from the store and
//! replaces the shared index BEFORE the reply leaves, so a removal is in force when its own answer is sent.
//!
//! Pattern: Observer (the commit is the event) + Unit of Work (the replace is part of ending the unit). Single writer: the store takes one
//! transaction at a time; `gate` serialises the refreshes, so a refresh that read an older state can never replace a newer one. A refresh that
//! fails (the store cannot be read, the role book cannot say which roles are admin roles) makes the index COLD: every answer is then
//! `Unavailable` for everyone (fail closed), never the old state. A unit that is rolled back changes nothing: the index still matches the store.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use fs_kernel_group_directory::groups::RoleBook;
use fs_lib_group_nesting::DepthLimit;
use tokio::sync::Mutex;

use crate::index::{GroupIndex, Snapshot};
use crate::index_load::{snapshot, stamp};
use crate::rights::SharedIndex;
use crate::store::Store;

/// Keeps the shared index current.
pub struct IndexKeeper {
    index: SharedIndex,
    roles: Arc<dyn RoleBook>,
    depth: RwLock<DepthLimit>,
    gate: Mutex<()>,
    /// Bumped by every `go_cold`: a refresh that read the store before a later `go_cold` must not replace the index (it would be stale for that write).
    generation: AtomicU64,
}

impl IndexKeeper {
    /// A keeper over a COLD index (nobody is answered until the first refresh).
    #[must_use]
    pub fn new(roles: Arc<dyn RoleBook>, depth: DepthLimit) -> Self {
        Self {
            index: Arc::new(RwLock::new(GroupIndex::cold())),
            roles,
            depth: RwLock::new(depth),
            gate: Mutex::new(()),
            generation: AtomicU64::new(0),
        }
    }

    /// The shared index the rules read.
    #[must_use]
    pub fn index(&self) -> SharedIndex {
        Arc::clone(&self.index)
    }

    /// The longest chain of nesting arcs the snapshots are built with.
    pub fn set_depth(&self, depth: DepthLimit) {
        *self.depth.write().unwrap_or_else(PoisonError::into_inner) = depth;
    }

    /// Makes the index cold, at once and without waiting (called before a commit is awaited, so a dropped request never leaves a stale warm
    /// index). The generation is bumped FIRST: a refresh that started earlier finds it changed when it wants to replace, and leaves the index cold.
    pub(crate) fn go_cold(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.replace(GroupIndex::cold());
    }

    /// Holds the refreshes (a test keeps a refresh from ever finishing).
    #[cfg(test)]
    pub(crate) async fn hold(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.gate.lock().await
    }

    fn replace(&self, next: GroupIndex) {
        *self.index.write().unwrap_or_else(PoisonError::into_inner) = next;
    }

    /// The generation a refresh starts at (taken BEFORE the store is read).
    pub(crate) fn ticket(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// Replaces the index with `built` if no `go_cold` happened since `ticket` (checked under the same lock the replace takes), else leaves it cold.
    pub(crate) fn finish_refresh<E>(&self, ticket: u64, built: Result<Snapshot, E>) {
        let mut index = self.index.write().unwrap_or_else(PoisonError::into_inner);
        if self.generation.load(Ordering::SeqCst) != ticket {
            return;
        }
        *index = built.map_or_else(|_| GroupIndex::cold(), GroupIndex::built);
    }

    /// Rebuilds the snapshot from the store and replaces the index; on any failure, or when a write began meanwhile, the index is cold.
    pub(crate) async fn refresh(&self, store: &Store) {
        let _one_at_a_time = self.gate.lock().await;
        let ticket = self.ticket();
        let depth = *self.depth.read().unwrap_or_else(PoisonError::into_inner);
        let c = store.read().await;
        let built = match stamp(&c).await {
            Ok(revision) => snapshot(&c, revision, depth, self.roles.as_ref()).await,
            Err(e) => Err(e),
        };
        drop(c);
        self.finish_refresh(ticket, built);
    }
}
