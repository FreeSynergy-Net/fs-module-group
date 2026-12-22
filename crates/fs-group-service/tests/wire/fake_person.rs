//! The fake service of the module person for the tests of the human mark: a form source on a real socket that answers the read
//! command `person.facts` by person id from a table the tests fill.
//!
//! Pattern: Test double (Fake server on a real socket); one fake runs per test process.

#![allow(dead_code, clippy::unused_async_trait_impl)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use capnp_rpc::new_client;
use fs_group_service::{COMMAND_FACTS, PersonFactsClient, PersonPlace};
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_rpc::{ServerIdentity, Serving, Shared, run_until_signal_serving};

pub type Table = Arc<Mutex<HashMap<String, String>>>;

/// The id that gets an answer that is no facts, the id that is refused, the id the fake does not know.
pub const GARBAGE: &str = "urn:uuid:00000000-0000-4000-8000-000000000001";
pub const REFUSED: &str = "urn:uuid:00000000-0000-4000-8000-000000000002";

pub struct FakePerson(Table);

/// The answers of `people.names.get` by the param `ref` (the whole text of the answer), and every command the fake was asked, in order.
pub fn names_table() -> &'static Table {
    static NAMES: OnceLock<Table> = OnceLock::new();
    NAMES.get_or_init(Table::default)
}

pub fn commands_seen() -> &'static Mutex<Vec<String>> {
    static SEEN: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    SEEN.get_or_init(Mutex::default)
}

/// The param `ref` of an invocation.
fn ref_param(params: &form_source::invoke_params::Reader<'_>) -> Result<String, capnp::Error> {
    for arg in params.get_args()? {
        if arg.get_path()?.to_str()? == "ref" {
            return Ok(arg.get_text()?.to_string()?);
        }
    }
    Ok(String::new())
}

impl form_source::Server for FakePerson {
    async fn hello(
        self: capnp::capability::Rc<Self>,
        _: form_source::HelloParams,
        mut results: form_source::HelloResults,
    ) -> Result<(), capnp::Error> {
        let mut out = results.get();
        out.set_level(1);
        out.set_provider("fake");
        Ok(())
    }

    async fn invoke(
        self: capnp::capability::Rc<Self>,
        params: form_source::InvokeParams,
        mut results: form_source::InvokeResults,
    ) -> Result<(), capnp::Error> {
        let params = params.get()?;
        let command = params.get_command()?.to_string()?;
        let id = params.get_record()?.to_string()?;
        commands_seen().lock().unwrap().push(command.clone());
        let answer = if command == "people.names.get" {
            let asked = ref_param(&params)?;
            names_table().lock().unwrap().get(&asked).cloned()
        } else if command != COMMAND_FACTS || id == REFUSED {
            None
        } else if id == GARBAGE {
            Some("maybe".to_owned())
        } else {
            // A person the table does not know is `unknown` for both, never `no`.
            let table = self.0.lock().unwrap();
            Some(
                table
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| facts(Answer::Open)),
            )
        };
        let mut out = results.get();
        if let Some(text) = answer {
            out.set_failed(false);
            out.init_result().set_text(text.as_str());
        } else {
            out.set_failed(true);
            out.init_problem().set_type("form-source-forbidden");
        }
        Ok(())
    }
}

/// The ONE fake service of this process: its socket and its table of answers.
pub fn fake() -> &'static (PathBuf, Table, tempfile::TempDir) {
    static FAKE: OnceLock<(PathBuf, Table, tempfile::TempDir)> = OnceLock::new();
    FAKE.get_or_init(|| {
        let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
        std::fs::set_permissions(
            dir.path(),
            std::os::unix::fs::PermissionsExt::from_mode(0o700),
        )
        .unwrap();
        let socket = dir.path().join("person.sock");
        let table: Table = Arc::default();
        let (path, shared) = (socket.clone(), Arc::clone(&table));
        std::thread::spawn(move || {
            let serving = Serving::new(ServerIdentity::new("fs-person-service", "0.4.0"));
            let _ = run_until_signal_serving(&path, serving, || async move {
                let client: form_source::Client = new_client(FakePerson(shared));
                Ok(Shared(client.client))
            });
        });
        // Wait on a thread of its own: the caller is inside a test runtime.
        let up = socket.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            tokio::task::LocalSet::new().block_on(&runtime, super::wait_up(&up));
        })
        .join()
        .unwrap();
        (socket, table, dir)
    })
}

/// The adapter over the fake, and the table to fill.
pub fn adapter() -> (PersonFactsClient, Table) {
    let (socket, table, _) = fake();
    let place = PersonPlace::new(socket, "/nonexistent/fs-person-service");
    (
        PersonFactsClient::over(Arc::new(fs_group_service::SocketRoute::new(place))),
        Arc::clone(table),
    )
}

/// The answer of `person.facts` for `agent`, as the carrier text (`supervised` is always open).
pub fn facts(agent: Answer) -> String {
    fs_kernel_person_directory::facts_wire::to_text(&PersonFactsAnswer::until_seat_rule(agent))
}

pub fn answer(table: &Table, person: &PersonRef, text: &str) {
    table
        .lock()
        .unwrap()
        .insert(person.id.canonical(), text.to_owned());
}

/// ONE source of people for the whole process: the tests share one fake service, so their ids must never meet.
pub fn people() -> Arc<FakePeople> {
    static PEOPLE: OnceLock<Arc<FakePeople>> = OnceLock::new();
    Arc::clone(PEOPLE.get_or_init(Arc::default))
}

pub fn person(id: &str) -> PersonRef {
    let mut p = people().human("x");
    p.id = fs_kernel_types::Reference::parse(id).unwrap();
    p
}
