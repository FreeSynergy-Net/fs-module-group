//! The human mark over the SOCKET: the adapter `PersonFactsClient` against a fake service of the module person that answers the
//! read command `person.facts` (the nesting rules on top of it are in `facts_nesting.rs`).
//!
//! Pattern: Test double (Fake server on a real socket) – one fake runs per process (fs-rpc keeps the request to stop once per
//! process); it answers by person id from a table the tests fill, and for three special ids it answers badly on purpose.
#![cfg(unix)]
#![allow(clippy::unused_async_trait_impl)]

mod wire;

use std::path::Path;
use std::time::Duration;

use fs_group_service::{PersonFactsClient, PersonPlace};
use fs_kernel_group_directory::groups::PersonFacts;
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire::{from_text, to_text};
use fs_rpc::SingleTimes;
use wire::fake_person::{GARBAGE, REFUSED, adapter, answer, facts as facts_text, people, person};

#[test]
fn facts_are_a_typed_answer_decoded_once() {
    for agent in [Answer::Yes, Answer::No, Answer::Open] {
        let one = PersonFactsAnswer::until_seat_rule(agent);
        assert_eq!(from_text(&to_text(&one)), Ok(one));
    }
    // the old text and every word that is no message are refused
    for bad in [
        "",
        "maybe",
        "agent=no supervised=unknown",
        "agent=true supervised=no",
        "zz",
    ] {
        assert!(from_text(bad).is_err(), "{bad:?}");
    }
}

#[tokio::test]
async fn the_adapter_maps_yes_no_and_unknown() {
    let (facts, table) = adapter();
    let people = people();
    let (a, b, c) = (people.human("A"), people.human("B"), people.human("C"));
    answer(&table, &a, &facts_text(Answer::No));
    answer(&table, &b, &facts_text(Answer::Yes));
    answer(&table, &c, &facts_text(Answer::Open));
    assert_eq!(facts.is_agent(&a).await.unwrap(), Some(false));
    assert_eq!(facts.is_supervised(&a).await.unwrap(), None);
    assert_eq!(facts.is_agent(&b).await.unwrap(), Some(true));
    // the supervised mark is not in force: always unknown, whatever the producer says
    assert_eq!(facts.is_supervised(&b).await.unwrap(), None);
    assert_eq!(facts.is_agent(&c).await.unwrap(), None);
    assert_eq!(facts.is_supervised(&c).await.unwrap(), None);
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
    let facts = PersonFactsClient::over(std::sync::Arc::new(fs_group_service::SocketRoute::new(
        place,
    )));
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
