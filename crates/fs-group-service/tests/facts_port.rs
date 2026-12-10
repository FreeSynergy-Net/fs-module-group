//! The human mark over the SOCKET: the adapter `PersonFactsClient` against a fake service of the module person that answers the
//! read command `person.facts`, and the nesting rules of the store running on top of it.
//!
//! Pattern: Test double (Fake server on a real socket) – one fake runs per process (fs-rpc keeps the request to stop once per
//! process); it answers by person id from a table the tests fill, and for three special ids it answers badly on purpose.
#![cfg(unix)]
#![allow(clippy::unused_async_trait_impl)]

mod wire;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicI64;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use capnp_rpc::new_client;
use fs_group::{Clock, LocalGroups};
use fs_group_directory::FakePeople;
use fs_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_group_directory::groups::{
    Error, GroupDraft, GroupNestings, GroupRecords, NestOutcome, NestingMode, PersonFacts,
    RequestAnswer, Right, Visibility,
};
use fs_group_service::{COMMAND_FACTS, Fact, Facts, PersonFactsClient, PersonPlace};
use fs_interfaces::formsource_capnp::form_source;
use fs_rpc::{ServerIdentity, Serving, Shared, SingleTimes, run_until_signal_serving};

type Table = Arc<Mutex<HashMap<String, String>>>;

/// The id that gets an answer that is no facts, the id that is refused, the id the fake does not know.
const GARBAGE: &str = "urn:uuid:00000000-0000-4000-8000-000000000001";
const REFUSED: &str = "urn:uuid:00000000-0000-4000-8000-000000000002";

struct FakePerson(Table);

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
        let answer = if command != COMMAND_FACTS || id == REFUSED {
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
                    .unwrap_or_else(|| "agent=unknown supervised=unknown".to_owned()),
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
fn fake() -> &'static (PathBuf, Table, tempfile::TempDir) {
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
            tokio::task::LocalSet::new().block_on(&runtime, wire::wait_up(&up));
        })
        .join()
        .unwrap();
        (socket, table, dir)
    })
}

/// The adapter over the fake, and the table to fill.
fn adapter() -> (PersonFactsClient, Table) {
    let (socket, table, _) = fake();
    let place = PersonPlace::new(socket, "/nonexistent/fs-person-service");
    (PersonFactsClient::new(place), Arc::clone(table))
}

fn answer(table: &Table, person: &PersonRef, text: &str) {
    table
        .lock()
        .unwrap()
        .insert(person.id.canonical(), text.to_owned());
}

/// ONE source of people for the whole process: the tests share one fake service, so their ids must never meet.
fn people() -> Arc<FakePeople> {
    static PEOPLE: OnceLock<Arc<FakePeople>> = OnceLock::new();
    Arc::clone(PEOPLE.get_or_init(Arc::default))
}

fn person(id: &str) -> PersonRef {
    let mut p = people().human("x");
    p.id = fs_types::Reference::parse(id).unwrap();
    p
}

#[test]
fn facts_are_a_closed_answer_parsed_once() {
    assert_eq!(Fact::Yes.as_option(), Some(true));
    assert_eq!(Fact::No.as_option(), Some(false));
    assert_eq!(Fact::Unknown.as_option(), None);
    let ok: Facts = "agent=no supervised=unknown".parse().unwrap();
    assert_eq!((ok.agent, ok.supervised), (Fact::No, Fact::Unknown));
    let swapped: Facts = "supervised=yes agent=yes".parse().unwrap();
    assert_eq!((swapped.agent, swapped.supervised), (Fact::Yes, Fact::Yes));
    for bad in [
        "",
        "maybe",
        "agent=no",
        "agent=true supervised=no",
        "agent=no agent=no supervised=no",
        "agent=no supervised=no extra=yes",
        "agent=NO supervised=no",
    ] {
        assert!(bad.parse::<Facts>().is_err(), "{bad:?}");
    }
}

#[tokio::test]
async fn the_adapter_maps_yes_no_and_unknown() {
    let (facts, table) = adapter();
    let people = people();
    let (a, b, c) = (people.human("A"), people.human("B"), people.human("C"));
    answer(&table, &a, "agent=no supervised=unknown");
    answer(&table, &b, "agent=yes supervised=yes");
    answer(&table, &c, "agent=unknown supervised=no");
    assert_eq!(facts.is_agent(&a).await.unwrap(), Some(false));
    assert_eq!(facts.is_supervised(&a).await.unwrap(), None);
    assert_eq!(facts.is_agent(&b).await.unwrap(), Some(true));
    assert_eq!(facts.is_supervised(&b).await.unwrap(), Some(true));
    assert_eq!(facts.is_agent(&c).await.unwrap(), None);
    assert_eq!(facts.is_supervised(&c).await.unwrap(), Some(false));
    // a person the service does not know: unknown, never "no"
    let stranger = people.unknown("S");
    assert_eq!(facts.is_agent(&stranger).await.unwrap(), None);
}

#[tokio::test]
async fn an_unreadable_answer_is_none_for_both_questions() {
    let (facts, _) = adapter();
    for id in [GARBAGE, REFUSED] {
        let p = person(id);
        assert_eq!(facts.is_agent(&p).await.unwrap(), None, "{id}");
        assert_eq!(facts.is_supervised(&p).await.unwrap(), None, "{id}");
    }
}

#[tokio::test]
async fn a_person_service_that_is_down_is_none() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let times = SingleTimes::default();
    let place = PersonPlace::new(
        dir.path().join("none.sock"),
        "/nonexistent/fs-person-service",
    )
    .with_times(SingleTimes {
        overall: Duration::from_millis(500),
        ..times
    });
    let facts = PersonFactsClient::new(place);
    let p = people().human("A");
    assert_eq!(facts.is_agent(&p).await.unwrap(), None);
    assert_eq!(facts.is_supervised(&p).await.unwrap(), None);
}

#[test]
fn the_service_does_not_start_without_the_place_of_the_person() {
    let why = PersonPlace::required(Path::new("relative-program"))
        .err()
        .unwrap();
    assert!(why.contains("XDG_RUNTIME_DIR"), "{why}");
    assert!(why.contains("does not start"), "{why}");
    // the real binary: no runtime dir, no place for the socket, exit 1, the setting named, no socket made
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_fs-group-service"))
        .env_remove("XDG_RUNTIME_DIR")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("XDG_RUNTIME_DIR"), "{said}");
}

fn draft(name: &str) -> GroupDraft {
    GroupDraft {
        name: name.to_owned(),
        kind: None,
        description: None,
        default_mode: NestingMode::BottomUp,
        visibility: Visibility::Everyone,
        sensitive: false,
        mirror: false,
    }
}

/// Through the facts port end to end: a person the module person does not know as human cannot approve a nesting request; a human can.
#[tokio::test]
async fn an_unmarked_person_cannot_approve_a_nesting_request_but_a_human_can() {
    let (facts, table) = adapter();
    let people = people();
    let me = people.human("Mia Owner");
    let (human, unmarked) = (people.human("Hana"), people.unknown("Nobody knows"));
    answer(&table, &me, "agent=no supervised=unknown");
    answer(&table, &human, "agent=no supervised=unknown");
    // `unmarked` has no entry: the fake says unknown for it
    let now = Arc::new(AtomicI64::new(1_700_000_000_000));
    let store = LocalGroups::open(
        ":memory:",
        me.clone(),
        Clock::from_counter(now),
        Arc::new(facts),
    )
    .await
    .unwrap()
    .with_people(people.clone());
    let by_human = store.as_actor(human.clone());
    let by_unmarked = store.as_actor(unmarked.clone());
    // the unmarked person owns the asked side; the human owns the child and asks
    let parent = by_unmarked.create(draft("parent")).await.unwrap().id;
    let child = by_human.create(draft("child")).await.unwrap().id;
    let Ok(NestOutcome::Requested(r)) = by_human
        .request_nesting(child, parent, NestingMode::BottomUp)
        .await
    else {
        panic!("a request")
    };
    assert!(matches!(
        by_unmarked
            .answer_nesting_request(r.id, r.revision, RequestAnswer::Approve)
            .await,
        Err(Error::Forbidden {
            right: Right::Manage,
            ..
        })
    ));
    // the same request, the same rules, a human on the asked side: approved
    let parent2 = store
        .as_actor(human.clone())
        .create(draft("parent2"))
        .await
        .unwrap()
        .id;
    let other = people.human("Other");
    answer(&table, &other, "agent=no supervised=unknown");
    let child2 = store
        .as_actor(other.clone())
        .create(draft("child2"))
        .await
        .unwrap()
        .id;
    let Ok(NestOutcome::Requested(r2)) = store
        .as_actor(other)
        .request_nesting(child2, parent2, NestingMode::BottomUp)
        .await
    else {
        panic!("a request")
    };
    assert!(
        by_human
            .answer_nesting_request(r2.id, r2.revision, RequestAnswer::Approve)
            .await
            .is_ok()
    );
}
