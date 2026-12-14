//! One command of the group module as an object, and the ONE place where the commands are registered.
//!
//! Pattern: Command (handler) in a Registry, "Replace Conditional with Polymorphism" - `apply` is a lookup by key, a new command is
//! a new object and one line of [`handlers`]. Deviation from the contract `fs_kernel_interfaces::object::Handler`: a command here takes the
//! context and the invocation of the `Stamped` (and the provider asked as that person) until the generic core (OM-4) replaces this.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::{Keyed, Registry};

use crate::commands::{Create, Delete, Restore, Update};
use crate::contract::GroupContract;
use crate::forms::refuse;
use crate::forms::{
    COMMAND_GROUP_ANCESTORS, COMMAND_GROUP_DESCENDANTS, COMMAND_INVITATION_LIST,
    COMMAND_INVITATION_MINE, COMMAND_MEMBER_EFFECTIVE, COMMAND_NESTING_LIST,
    COMMAND_NESTING_REQUESTS, SCOPE_ANCESTORS, SCOPE_DESCENDANTS, SCOPE_EFFECTIVE,
    SCOPE_INVITATIONS, SCOPE_INVITATIONS_MINE, SCOPE_NESTING_REQUESTS, SCOPE_NESTINGS,
};
use crate::invite_cmds;
use crate::member_cmds::{MemberAdd, MemberList, MemberRemove, MemberRole};
use crate::nest_cmds;
use crate::read_cmds::{Get, List, Search};
use crate::scope::{OpenReading, Readings};
use crate::shower::Shower;
use fs_kernel_person_directory::PersonLookup;

/// What a command works on: the provider asked as the person of this request, and whether it is the sample data.
pub(crate) struct Unit<G> {
    pub provider: Arc<G>,
    pub sample: bool,
    /// The names of people for the rows, and the port a proposal for an address goes through.
    pub shower: Shower,
    pub lookup: Arc<dyn PersonLookup>,
    /// The scopes beyond `groups` and `members`, by head.
    pub readings: Rc<Readings<G>>,
}

impl<G> Unit<G> {
    /// A write is refused on the sample data (read only).
    pub fn writable(&self) -> Result<(), Refusal> {
        if self.sample {
            return Err(refuse(
                "forbidden",
                403,
                "the sample data is read only, nothing is written",
            ));
        }
        Ok(())
    }
}

/// The answer of a command: a boxed local future (modules run in a `LocalSet`).
pub(crate) type Reply<'a> = Pin<Box<dyn Future<Output = Result<Applied, Refusal>> + 'a>>;

/// Pattern: Command (handler) - runs ONE command key ([`Keyed::key`] = the contract key). It never checks rights (`Guarded` asked
/// the rules before) and never reads a sender from the arguments.
pub(crate) trait GroupCommand<G>: Keyed {
    /// Run the command `what` of `who` on `unit`.
    fn run<'a>(&'a self, unit: &'a Unit<G>, who: &'a Context, what: &'a Invocation) -> Reply<'a>;
}

/// The commands of the module, by key.
pub(crate) type Handlers<G> = Registry<dyn GroupCommand<G>>;

/// A read command that opens the scope `reading` and answers `word:<n>`.
fn open(key: &'static str, reading: &'static str, word: &'static str) -> OpenReading {
    OpenReading { key, reading, word }
}

/// Every command of the module: the ONE place of registration.
pub(crate) fn handlers<G: GroupContract>() -> Handlers<G> {
    let all: [Box<dyn GroupCommand<G>>; 27] = [
        // `Get`, `List`, `Search`: only until OM-4 (see `read_cmds.rs`).
        Box::new(Get),
        Box::new(List),
        Box::new(Search),
        Box::new(MemberList),
        Box::new(Create),
        Box::new(Update),
        Box::new(Delete),
        Box::new(Restore),
        Box::new(MemberAdd),
        Box::new(MemberRole),
        Box::new(MemberRemove),
        Box::new(nest_cmds::Request),
        Box::new(nest_cmds::Effect),
        Box::new(nest_cmds::Answer),
        Box::new(nest_cmds::Withdraw),
        Box::new(nest_cmds::Mode),
        Box::new(nest_cmds::Remove),
        Box::new(invite_cmds::Send),
        Box::new(invite_cmds::Answer),
        Box::new(invite_cmds::Revoke),
        Box::new(open(COMMAND_NESTING_LIST, SCOPE_NESTINGS, "nesting-list")),
        Box::new(open(
            COMMAND_NESTING_REQUESTS,
            SCOPE_NESTING_REQUESTS,
            "nesting-requests",
        )),
        Box::new(open(
            COMMAND_GROUP_ANCESTORS,
            SCOPE_ANCESTORS,
            "group-ancestors",
        )),
        Box::new(open(
            COMMAND_GROUP_DESCENDANTS,
            SCOPE_DESCENDANTS,
            "group-descendants",
        )),
        Box::new(open(
            COMMAND_MEMBER_EFFECTIVE,
            SCOPE_EFFECTIVE,
            "member-effective",
        )),
        Box::new(open(
            COMMAND_INVITATION_LIST,
            SCOPE_INVITATIONS,
            "invitation-list",
        )),
        Box::new(open(
            COMMAND_INVITATION_MINE,
            SCOPE_INVITATIONS_MINE,
            "invitation-mine",
        )),
    ];
    let mut handlers = Handlers::new();
    for one in all {
        handlers
            .register(one)
            .expect("the command keys are different, non-empty constants");
    }
    handlers
}
