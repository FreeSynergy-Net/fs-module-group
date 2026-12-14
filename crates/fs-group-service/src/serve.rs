//! `fs-group-service serve`: the options, the data folder, the store, the serving.
//!
//! Pattern: Template method over fs-rpc `run_until_signal_serving` – registers the signals, binds the socket (a second server on the
//! same socket does not start: it is served by somebody else, so one service per person), starts the heartbeat, opens the store, serves until a signal or
//! `Control.stop`. The data lives in `$XDG_DATA_HOME/freesynergy/modules/group/` (0700). Returns the exit code. Without the person
//! "me" of the module person the service does not start (it waits a while, then says so in one line).

use std::ffi::OsString;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use fs_kernel_group_directory::groups::PersonFacts;
use fs_kernel_interfaces::owner::LocalOwner;
use fs_kernel_person_directory::PersonLookup;
use fs_rpc::{
    FixedPerson, OsUserIsPerson, Ports, ServerIdentity, ServerOptions, Serving, Start,
    default_data_dir, run_until_signal_serving,
};

use crate::build::{NAME, build, build_over};
use crate::core::GroupCore;
use crate::rules::GroupRules;
use crate::wait_me::{OWNER_RETRY_EVERY, OWNER_RETRY_FOR, no_me_message, wait_for_owner};

/// The name of the module for the socket (`$XDG_RUNTIME_DIR/freesynergy/group.sock`), for `Control.version` and for the data folder
/// `modules/group`: the module name is the contract name.
pub const PROGRAM: &str = crate::forms::PROVIDER;
/// The name of the sample service for its socket (`group-sample.sock`): never the file of the real module.
pub const SAMPLE_PROGRAM: &str = "group-sample";

const USAGE: &str = "fs-group-service [serve] [--socket PATH] [--data DIR] [--instance DOMAIN] [--sample]\nDefaults: $XDG_RUNTIME_DIR/freesynergy/group.sock (group-sample.sock with --sample), $XDG_DATA_HOME/freesynergy/modules/group\nServes the form source of the module group (forms rows for groups and members, single-record for a group; reads group.get, group.list, group.search, group.member.list); the actor of a request is the person of the connection.\n--sample serves the fixed sample groups (read only, nothing is written; hello says fake; its own socket). Without --sample the service waits up to 30 s for the person \"me\" of the module person.";

/// The socket name of the service: the real one, or the sample one.
#[must_use]
pub const fn socket_program(sample: bool) -> &'static str {
    if sample { SAMPLE_PROGRAM } else { PROGRAM }
}

/// The words of `serve` with the data folder of this module where none was given; a leading `serve` is dropped.
fn words(args: impl IntoIterator<Item = OsString>) -> Vec<OsString> {
    let mut args: Vec<OsString> = args.into_iter().collect();
    if args.first().is_some_and(|a| a == "serve") {
        args.remove(0);
    }
    if !args.iter().any(|a| a == "--data")
        && let Some(dir) = default_data_dir(&format!("modules/{PROGRAM}"))
    {
        args.push("--data".into());
        args.push(dir.into_os_string());
    }
    args
}

/// The words without `--sample`, and whether it was there (the one word of this module that fs-rpc does not know).
fn take_sample(args: Vec<OsString>) -> (bool, Vec<OsString>) {
    let sample = args.iter().any(|a| a == "--sample");
    (
        sample,
        args.into_iter().filter(|a| a != "--sample").collect(),
    )
}

/// Run the server with `args` for the person `owner` names, showing names from `names` and asking the human mark from `facts` (both required: there is no default); the exit code: 0 after a signal or
/// `--help`, 2 for a mistake in the words, 1 when there is no owner or serving failed.
#[must_use]
pub fn serve_command(
    args: impl IntoIterator<Item = OsString>,
    owner: &dyn LocalOwner,
    names: &Arc<dyn PersonLookup>,
    facts: &Arc<dyn PersonFacts>,
) -> i32 {
    serve_with(args, owner, names, facts, &mut io::stderr())
}

/// [`serve_command`] with the words for the person written to `err` (a test reads them).
#[must_use]
pub fn serve_with(
    args: impl IntoIterator<Item = OsString>,
    owner: &dyn LocalOwner,
    names: &Arc<dyn PersonLookup>,
    facts: &Arc<dyn PersonFacts>,
    err: &mut dyn Write,
) -> i32 {
    serve_waiting(
        args,
        owner,
        names,
        facts,
        err,
        (OWNER_RETRY_EVERY, OWNER_RETRY_FOR),
    )
}

/// [`serve_with`] with the time to wait for the person "me" as `(every, within)`; a test makes it short.
#[must_use]
pub fn serve_waiting(
    args: impl IntoIterator<Item = OsString>,
    owner: &dyn LocalOwner,
    names: &Arc<dyn PersonLookup>,
    facts: &Arc<dyn PersonFacts>,
    err: &mut dyn Write,
    (every, within): (Duration, Duration),
) -> i32 {
    let (sample, args) = take_sample(words(args));
    let options = match ServerOptions::parse(socket_program(sample), args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!("{USAGE}");
            return 0;
        }
        Err(problem) => {
            let _ = writeln!(err, "{NAME}: {problem}");
            return 2;
        }
    };
    let (socket, data) = (options.socket, options.data);
    // The heartbeat starts right after the bind, before the store is opened (fs-rpc `Serving::with_heartbeat`), on every system.
    let serving =
        Serving::new(ServerIdentity::new(NAME, env!("CARGO_PKG_VERSION"))).with_heartbeat();
    let served = if sample {
        run_until_signal_serving(&socket, serving, || async move {
            let sample = fs_kernel_group_directory::sample();
            let me = sample.groups.asker();
            let people: Arc<dyn PersonLookup> = sample.people.clone();
            let ports = Ports::new(OsUserIsPerson, FixedPerson(me.clone()));
            let core = GroupCore::sample(
                Arc::new(sample.groups),
                people,
                Box::new(GroupRules::new(me)),
            );
            Ok(build_over(core, ports))
        })
    } else {
        // Without a "me" the service does not start: no anonymous owner, no placeholder. The module person makes "me" at its first start.
        let me = match wait_for_owner(owner, every, within) {
            Ok(me) => me,
            Err(why) => {
                let _ = writeln!(err, "{NAME}: {}", no_me_message(&why));
                return 1;
            }
        };
        let (names, facts) = (Arc::clone(names), Arc::clone(facts));
        let start = Start::new(data, OsUserIsPerson).with_owner(me);
        run_until_signal_serving(&socket, serving, || async move {
            build(&start, names, facts).await
        })
    };
    match served {
        Ok(()) => 0,
        Err(e) if e.kind() == io::ErrorKind::Interrupted => {
            let _ = writeln!(err, "{NAME}: {e}");
            0
        }
        Err(e) => {
            let _ = writeln!(err, "{NAME}: {e}");
            1
        }
    }
}
