//! The ports the shipped binary builds (`socket_ports`, as `main.rs` does) never send `person.facts` over the socket.
//!
//! Pattern: Scenario test (fake person service on a real socket; every command it receives is recorded).
//! Floor: names and the human/AI mark come over `people.names.get` / `people.names.find` only.
#![cfg(unix)]
#![allow(clippy::unused_async_trait_impl)]

mod wire;

use fs_group_service::{PersonPlace, socket_ports};
use fs_kernel_group_directory::groups::shared::BasicValue as _;
use wire::fake_person::{commands_seen, fake, names_table, people};

#[tokio::test]
async fn the_binary_ports_ask_only_the_names_commands() {
    let place = PersonPlace::new(&fake().0, "/nonexistent/fs-person-service");
    let (names, facts) = socket_ports(place);
    let people = people();
    let (ai, human) = (people.human("Ai Bot"), people.human("Hu Man"));
    for (p, name, mark) in [(&ai, "Ai Bot", "yes"), (&human, "Hu Man", "no")] {
        let id = p.id.canonical();
        names_table().lock().unwrap().insert(
            id.clone(),
            format!("person={id}\nname={name}\nagent={mark}\n"),
        );
    }
    assert_eq!(
        names.display(&human).await.unwrap().unwrap().name(),
        "Hu Man"
    );
    assert_eq!(facts.is_agent(&human).await.unwrap(), Some(false));
    assert_eq!(facts.is_agent(&ai).await.unwrap(), Some(true));
    assert_eq!(facts.is_supervised(&human).await.unwrap(), None);
    let seen = commands_seen().lock().unwrap().clone();
    assert!(!seen.is_empty(), "the fake was asked");
    for command in &seen {
        assert!(
            command == "people.names.get" || command == "people.names.find",
            "the binary path sent {command}"
        );
    }
}
