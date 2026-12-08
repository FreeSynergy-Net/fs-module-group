//! The factory of the capability of one connection.
//!
//! Pattern: Factory – `GroupService` hands every connection fs-rpc accepts the `FormSource` of the one `Guarded<GroupCore>` (rights
//! asked by `GroupRules` before every change and every read, never by this file). The caller is read by the system (`SO_PEERCRED`
//! on Unix); a connection whose caller the system does not tell is dropped by fs-rpc and reported to `refused`. Every admitted
//! connection acts for the one person of this installation (`FixedPerson`), the owner read once at the start.

use std::rc::Rc;

use fs_group_directory::groups::{GroupMemberships, GroupRecords};
use fs_rpc::{
    ActorOfConnection, Caller, CallerError, FixedPerson, Guarded, OsUserIsPerson, PerConnection,
    Ports,
};
use fs_types::PersonRef;

use crate::core::GroupCore;

/// The service: one provider behind one guarded core, one `FormSource` per connection.
pub struct GroupService<A: GroupRecords + GroupMemberships + 'static> {
    guarded: Guarded<GroupCore<A>>,
    refused: Rc<dyn Fn(&CallerError)>,
    /// What lives as long as the service (the heartbeat); dropped with it.
    keep: Vec<Box<dyn std::any::Any>>,
}

impl<A: GroupRecords + GroupMemberships + 'static> GroupService<A> {
    /// Serve `core`: every admitted connection is a person (the OS user of the service) acting for `owner`.
    ///
    /// # Panics
    /// Outside a `LocalSet`: `Guarded::new` starts the pump of the change feed as a local task.
    pub fn new(
        core: GroupCore<A>,
        owner: PersonRef,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self::with_actor(core, OsUserIsPerson, owner, refused)
    }

    /// [`new`](Self::new) with another source of "person or bot" (a test that shows a bot is refused).
    ///
    /// # Panics
    /// As [`new`](Self::new).
    pub fn with_actor(
        core: GroupCore<A>,
        actor: impl ActorOfConnection + 'static,
        owner: PersonRef,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self::guarding(core, Ports::new(actor, FixedPerson(owner)), refused)
    }

    /// Serve `core` behind the wrapper with the `ports` of a composition root (the one way `FormSource` leaves this module).
    ///
    /// # Panics
    /// As [`new`](Self::new).
    pub fn guarding(
        core: GroupCore<A>,
        ports: Ports,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        Self {
            guarded: Guarded::new(core, ports),
            refused: Rc::new(refused),
            keep: Vec::new(),
        }
    }

    /// Keep `thing` alive as long as the service serves.
    #[must_use]
    pub fn keeping(mut self, thing: impl std::any::Any) -> Self {
        self.keep.push(Box::new(thing));
        self
    }
}

impl<A: GroupRecords + GroupMemberships + 'static> PerConnection for GroupService<A> {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.guarded.connect(caller).client
    }

    fn refused(&mut self, why: &CallerError) {
        (self.refused)(why);
    }
}
