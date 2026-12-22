//! The nesting rules of the store running on top of the human mark that the adapter reads from the fake service of the person.
//!
//! Pattern: Test fixture cases (the store with the adapter as its facts port, one handle per asking person).

#![cfg(unix)]

mod wire;

use std::sync::Arc;
use std::sync::atomic::AtomicI64;

use fs_group::{Clock, LocalGroups};
use fs_kernel_group_directory::groups::{
    Error, GroupDraft, GroupNestings, GroupRecords, NestOutcome, NestingMode, RequestAnswer, Right,
    Visibility,
};
use fs_kernel_interfaces::decision::Answer;
use fs_kernel_types::BasicValue as _;
use wire::fake_person::{adapter, answer, facts as facts_text, people};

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
    answer(&table, &me, &facts_text(Answer::No));
    answer(&table, &human, &facts_text(Answer::No));
    // `unmarked` is a human while she makes the group (an unmarked creator is refused since 0.3.2); her entry is dropped after.
    answer(&table, &unmarked, &facts_text(Answer::No));
    let now = Arc::new(AtomicI64::new(1_700_000_000_000));
    let store = LocalGroups::open(
        ":memory:",
        me.clone(),
        Clock::from_counter(now),
        Arc::new(facts),
        people.clone(),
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
    // no entry: the fake says unknown for her from now on
    table.lock().unwrap().remove(&unmarked.id.canonical());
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
    answer(&table, &other, &facts_text(Answer::No));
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
