//! The NARROW names client over the SOCKET of the module person: display names and the human/AI mark only, `person.facts` never.
//!
//! Pattern: Scenario test + kit-style mutant (fake person service on a real socket; the maker path `made_without_link`).
//! Floor: only a clear `agent=no` adds a member; open, garbage, missing, repeated, an error or a down line refuse; `supervised` is
//! never read; the command `person.facts` is never sent.
#![cfg(unix)]
#![allow(clippy::unused_async_trait_impl)]

mod wire;

use std::time::Duration;

use fs_group_service::{
    NamesRoute, PersonFactsClient, PersonNames, PersonPlace, made_without_link,
};
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::PersonFacts;
use fs_kernel_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_person_directory::PersonLookup as _;
use fs_rpc::{Caller, SingleTimes, Start};
use tokio::task::LocalSet;
use wire::fake_person::{GARBAGE, REFUSED, commands_seen, fake, names_table, people, person};
use wire::{Wire, field};

fn put(p: &PersonRef, name: &str, tail: &str) {
    let id = p.id.canonical();
    let text = format!("person={id}\nname={name}\n{tail}");
    names_table().lock().unwrap().insert(id, text);
}

fn place() -> PersonPlace {
    PersonPlace::new(&fake().0, "/nonexistent/fs-person-service")
}

fn facts() -> PersonFactsClient {
    PersonFactsClient::over(std::sync::Arc::new(NamesRoute::new(place())))
}

/// The fail-closed kit of the human mark: the answers that are not a clear `no` must never read as a human.
async fn kit_open_is_never_a_human(port: &dyn PersonFacts) {
    let people = people();
    for (tail, label) in [
        ("agent=unknown", "unknown"),
        ("", "missing"),
        ("agent=maybe", "garbage"),
        ("agent=no\nagent=no", "repeated"),
    ] {
        let p = people.human(label);
        put(&p, "Some One", tail);
        assert_eq!(port.is_agent(&p).await.unwrap(), None, "{label}");
    }
    for id in [GARBAGE, REFUSED] {
        assert_eq!(port.is_agent(&person(id)).await.unwrap(), None, "{id}");
    }
    let stranger = people.unknown("Stranger");
    assert_eq!(
        port.is_agent(&stranger).await.unwrap(),
        None,
        "unknown person"
    );
}

/// MUTANT: reads an open mark as "not an agent" (a human). The kit must catch it.
struct OpenIsHuman(PersonFactsClient);

#[async_trait::async_trait]
impl PersonFacts for OpenIsHuman {
    async fn is_agent(
        &self,
        p: &PersonRef,
    ) -> fs_kernel_group_directory::groups::Result<Option<bool>> {
        Ok(Some(self.0.is_agent(p).await?.unwrap_or(false)))
    }
    async fn is_supervised(
        &self,
        p: &PersonRef,
    ) -> fs_kernel_group_directory::groups::Result<Option<bool>> {
        self.0.is_supervised(p).await
    }
}

#[tokio::test]
async fn yes_is_an_agent_no_is_a_human_and_supervised_is_never_known() {
    let people = people();
    let (ai, human) = (people.human("Ai Bot"), people.human("Hu Man"));
    put(&ai, "Ai Bot", "agent=yes");
    put(&human, "Hu Man", "agent=no");
    let facts = facts();
    assert_eq!(facts.is_agent(&ai).await.unwrap(), Some(true));
    assert_eq!(facts.is_agent(&human).await.unwrap(), Some(false));
    // `supervised` is never asked or read: the answer has no such key, and one that carries it is outside the shared grammar (refused)
    let sneaky = people.human("Su Pervised");
    put(&sneaky, "Su Pervised", "agent=no\nsupervised=yes");
    assert_eq!(facts.is_agent(&sneaky).await.unwrap(), None);
    assert_eq!(facts.is_supervised(&human).await.unwrap(), None);
    assert_eq!(facts.is_supervised(&ai).await.unwrap(), None);
    let names = PersonNames::over(std::sync::Arc::new(NamesRoute::new(place())));
    assert_eq!(
        names.display(&human).await.unwrap().unwrap().name(),
        "Hu Man"
    );
    assert!(
        !commands_seen()
            .lock()
            .unwrap()
            .iter()
            .any(|c| c == "person.facts")
    );
}

#[tokio::test]
async fn open_garbage_missing_repeated_and_errors_are_never_a_human() {
    kit_open_is_never_a_human(&facts()).await;
}

#[tokio::test]
#[should_panic(expected = "unknown")]
async fn the_kit_turns_red_when_open_is_treated_as_a_human() {
    kit_open_is_never_a_human(&OpenIsHuman(facts())).await;
}

#[tokio::test]
async fn a_person_service_that_is_down_is_never_a_human() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let down = PersonPlace::new(
        dir.path().join("none.sock"),
        "/nonexistent/fs-person-service",
    )
    .with_times(SingleTimes {
        overall: Duration::from_millis(500),
        ..SingleTimes::default()
    });
    let facts = PersonFactsClient::over(std::sync::Arc::new(NamesRoute::new(down)));
    assert_eq!(facts.is_agent(&people().human("D")).await.unwrap(), None);
}

/// The `may` of the page of the members of `group`.
async fn members_may(source: &form_source::Client, group: &str) -> Vec<String> {
    use fs_kernel_interfaces::common_capnp::cursor;
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form("rows@1.0.0");
        p.set_scope(format!("members?group={group}").as_str());
        p.set_limit(100);
        let _: cursor::Builder<'_> = p.init_cursor();
    }
    let answer = request.send().promise.await.unwrap();
    let page = answer.get().unwrap().get_page().unwrap();
    page.get_may()
        .unwrap()
        .iter()
        .map(|t| t.unwrap().to_string().unwrap())
        .collect()
}

#[test]
fn without_a_neighbour_the_maker_uses_the_socket_with_names_and_offers_adding_but_adds_only_a_clear_human()
 {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (me, ai, human, open) = {
        let p = people();
        (
            p.human("Mia Owner"),
            p.human("Ai Two"),
            p.human("Hu Two"),
            p.human("Op Two"),
        )
    };
    put(&me, "Mia Owner", "agent=no");
    put(&ai, "Ai Two", "agent=yes");
    put(&human, "Hu Two", "agent=no");
    put(&open, "Op Two", "agent=unknown");
    LocalSet::new().block_on(&runtime, async {
        let start =
            Start::new(dir.path().join("data"), |_: &Caller| Actor::Person).with_owner(me.clone());
        let mut made = made_without_link(&start, Some(place())).await.unwrap();
        let client = made.bootstrap(&Caller::new("1000", None));
        let wire = Wire(form_source::Client { client }, Box::new(()));
        let made = wire
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        assert!(!made.failed, "{made:?}");
        let group = made.record;
        // has_people on this path: the page offers adding, and the owner's row carries her name
        assert_eq!(members_may(&wire.0, &group).await, ["group.member.add"]);
        let rows = wire
            .page("rows@1.0.0", &format!("members?group={group}"))
            .await;
        assert_eq!(field(&rows[0], "person"), Some("Mia Owner"), "{rows:?}");
        let add = |p: &PersonRef| {
            let args = [("group", group.clone()), ("person", p.id.canonical())];
            let wire = &wire;
            async move {
                let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
                wire.invoke("group.member.add", "", &args).await
            }
        };
        assert!(!add(&human).await.failed, "a clear human is added");
        for refused in [&ai, &open] {
            let said = add(refused).await;
            assert!(said.failed, "{said:?}");
        }
    });
    assert!(
        !commands_seen()
            .lock()
            .unwrap()
            .iter()
            .any(|c| c == "person.facts"),
        "person.facts is never sent on this path"
    );
}

#[test]
fn without_a_place_the_maker_starts_without_people() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let me = FakePeople::new().human("Mia Owner");
    LocalSet::new().block_on(&runtime, async {
        let start = Start::new(dir.path().join("data"), |_: &Caller| Actor::Person).with_owner(me);
        let mut made = made_without_link(&start, None).await.unwrap();
        let client = made.bootstrap(&Caller::new("1000", None));
        let source = form_source::Client { client };
        // no way to the people: the owner is no known human, so nothing is created and nothing is offered
        let wire = Wire(source, Box::new(()));
        let created = wire.invoke("group.create", "", &[("name", "Club")]).await;
        assert!(created.failed, "{created:?}");
    });
}

/// G1: the person service answers for ANOTHER person than the one asked (a wrong or malicious answer): the route says nothing, so
/// no name is shown and the mark is never read as a human.
#[tokio::test]
async fn an_answer_about_another_person_is_no_answer() {
    let people = people();
    let (asked, other) = (people.human("Asked"), people.human("Other"));
    let text = format!(
        "person={}\nname=Other Person\nagent=no",
        other.id.canonical()
    );
    names_table()
        .lock()
        .unwrap()
        .insert(asked.id.canonical(), text);
    assert_eq!(facts().is_agent(&asked).await.unwrap(), None);
    let names = PersonNames::over(std::sync::Arc::new(NamesRoute::new(place())));
    assert!(names.display(&asked).await.unwrap().is_none());
}
