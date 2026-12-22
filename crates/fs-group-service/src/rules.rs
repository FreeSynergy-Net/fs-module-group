//! The rights of the group module, for `fs_rpc::Guarded`.
//!
//! Pattern: Strategy – the `RightsRules` of the data kind Group: writing and reading only the owner (the person "me" of
//! this installation), on a living connection, as a person themselves
//! (`Context::in_person`): a bot, an AI, a run on the person's seat and every actor not proven a person are refused. Honest: the transport admits only the OS user of the service, so these rules are the second
//! lock. The commands the rules know are exactly the ones `catalog/commands.json` declares (the embedded copy): a command that is
//! not in it (nor one of the words of the door itself: `form.read`, `change.watch`, ...) is denied here too (`NO_RULE`, fail closed), though the door answers `unknown-command` 404 from the declaration
//! first. What a command needs beyond that is the right the contract asks for the method it calls (`Manage`, `AddMembers`, the
//! invited person herself, ...): asked ONCE, by the provider, as the person of the request, never again here and never skipped.

use std::collections::BTreeSet;

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Allowed, Ask, Caller, Context, Denied, HiddenReason, READ_COMMAND, REVERT_COMMAND, RightsRules,
    START_COMMAND, Verdict, WATCH_COMMAND,
};
use fs_kernel_interfaces::object::CheckedName as _;
use fs_kernel_module::{CommandKind, read_commands};
use fs_kernel_types::PersonRef;

/// The reason when the caller is not proven a person.
pub const NOT_A_PERSON: &str = "not-a-person";
/// The reason when there is no living connection behind the context.
pub const NO_CONNECTION: &str = "no-connection";
/// The reason when the command has no rule (it is not declared by the module).
pub const NO_RULE: &str = "no-rule";
/// The reason when the context acts for another person than the owner of this installation.
pub const NOT_THE_OWNER: &str = "not-the-owner";

/// The rules of the group module: the owner, and only the owner.
#[derive(Clone, Debug)]
pub struct GroupRules {
    owner: PersonRef,
    /// The keys of the commands the module declares: the only ones that have a rule.
    ruled: BTreeSet<String>,
}

impl GroupRules {
    /// The rules for the installation whose person is `owner`.
    ///
    /// # Panics
    /// Never in practice: the embedded `commands.json` is held readable by a test.
    #[must_use]
    pub fn new(owner: PersonRef) -> Self {
        let commands = read_commands(include_str!("../data/commands.json"), |_| CommandKind::Set)
            .expect("the embedded commands.json reads");
        // the words of the door itself (reading a record, watching, taking back, starting a run) are asked too
        let door = [READ_COMMAND, WATCH_COMMAND, REVERT_COMMAND, START_COMMAND].map(str::to_owned);
        let ruled = commands
            .into_iter()
            .map(|c| c.key.as_str().to_owned())
            .chain(door)
            .collect();
        Self { owner, ruled }
    }

    /// Why `who` may not, or `None` if `who` is the owner.
    fn refusal(&self, who: &Context) -> Option<&'static str> {
        if !who.in_person() {
            return Some(NOT_A_PERSON);
        }
        if !matches!(who.caller(), Caller::Connection { .. }) {
            return Some(NO_CONNECTION);
        }
        (who.person() != &self.owner).then_some(NOT_THE_OWNER)
    }
}

impl Decide<Ask<'_>> for GroupRules {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, ask: &Ask<'_>) -> Verdict {
        if !self.ruled.contains(ask.command) {
            return Ruling::No(Denied::fixed(NO_RULE));
        }
        self.refusal(ask.who)
            .map_or(Ruling::Yes(Allowed::new()), |reason| {
                Ruling::No(Denied::fixed(reason))
            })
    }
}

impl RightsRules for GroupRules {
    fn hidden(&self, who: &Context, _record: &str, _field: &str) -> Option<HiddenReason> {
        self.refusal(who).map(|_| HiddenReason::NoRight)
    }
}
