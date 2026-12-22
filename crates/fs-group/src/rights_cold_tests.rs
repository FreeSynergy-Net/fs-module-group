//! More kit rows of `GroupRights`: the cold index, the replaced snapshot, the poisoned lock, the record that is no group.
//!
//! Pattern: Conformance kit (one row per way the rule answers or refuses).

use std::sync::Arc;

use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{Actor, Ask, RightsRules, Seen};
use fs_kernel_types::Utc;

use crate::index::{GroupFact, GroupIndex};
use crate::rights_tests::{
    OPEN, OWNER, PLAIN, ask, context, decide, gid, ready, record, rules, snapshot,
};

#[test]
fn a_cold_index_hides_everything_and_decides_not_yet_for_everyone() {
    let (r, _) = rules(GroupIndex::cold());
    for actor in [Actor::Person, Actor::Bot] {
        let who = context(OWNER, actor);
        assert_eq!(r.sees(&who, &record(gid(OPEN))), Seen::Hidden);
        let v = r.decide(&Ask::new(
            &who,
            "group.get",
            Some(&record(gid(OPEN))),
            Utc::from_millis(0),
        ));
        assert!(matches!(v, Ruling::NotYet(_)));
    }
    assert!(matches!(
        ask(&context(OWNER, Actor::Person), "group.list", None),
        Ruling::NotYet(_)
    ));
}

#[test]
fn a_removal_is_in_force_at_once_after_the_writer_replaces_the_snapshot() {
    let (r, shared) = ready();
    let owner = context(OWNER, Actor::Person);
    assert!(decide(&r, &owner, "group.update", Some(OPEN)));
    *shared.write().unwrap() = GroupIndex::built(snapshot(2, false));
    assert!(!decide(&r, &owner, "group.update", Some(OPEN)));
}

#[test]
fn a_newer_head_makes_the_rule_cold_again() {
    let (r, shared) = ready();
    let owner = context(OWNER, Actor::Person);
    shared.write().unwrap().verify(9);
    assert_eq!(r.sees(&owner, &record(gid(OPEN))), Seen::Hidden);
}

#[test]
fn a_group_that_turns_sensitive_is_hidden_from_an_ai_in_the_next_snapshot() {
    let (r, shared) = ready();
    let ai = context(PLAIN, Actor::Bot);
    assert_eq!(r.sees(&ai, &record(gid(OPEN))), Seen::Visible);
    let mut next = snapshot(2, true);
    next.groups.insert(gid(OPEN), GroupFact { sensitive: true });
    *shared.write().unwrap() = GroupIndex::built(next);
    assert_eq!(r.sees(&ai, &record(gid(OPEN))), Seen::Hidden);
}

#[test]
fn a_poisoned_lock_answers_cold_for_everyone() {
    let (r, shared) = ready();
    let s2 = Arc::clone(&shared);
    let _ = std::thread::spawn(move || {
        let _g = s2.write().unwrap();
        panic!("writer died");
    })
    .join();
    let human = context(OWNER, Actor::Person);
    assert_eq!(r.sees(&human, &record(gid(OPEN))), Seen::Hidden);
    assert!(matches!(
        r.decide(&Ask::new(
            &human,
            "group.get",
            Some(&record(gid(OPEN))),
            Utc::from_millis(0)
        )),
        Ruling::NotYet(_)
    ));
    assert!(matches!(
        r.decide(&Ask::new(&human, "group.list", None, Utc::from_millis(0))),
        Ruling::NotYet(_)
    ));
}

#[test]
fn a_record_that_is_no_group_is_hidden_from_an_ai_until_its_group_can_be_resolved() {
    let (r, _) = ready();
    assert_eq!(
        r.sees(&context(PLAIN, Actor::Bot), "https://example.org/member/1"),
        Seen::Hidden
    );
    assert_eq!(
        r.sees(
            &context(PLAIN, Actor::Person),
            "https://example.org/member/1"
        ),
        Seen::Visible
    );
}

#[test]
fn a_right_word_without_a_record_is_refused_and_a_sight_word_goes_on() {
    let (r, _) = ready();
    let owner = context(OWNER, Actor::Person);
    for word in [
        "group.update",
        "group.member.add",
        "nesting.remove",
        "invitation.send",
    ] {
        assert!(!decide(&r, &owner, word, None), "{word}");
    }
    assert!(decide(&r, &owner, "group.list", None));
}

#[test]
fn a_record_that_is_no_group_is_hidden_from_a_human_while_the_index_is_cold() {
    let (r, _) = rules(GroupIndex::cold());
    assert_eq!(
        r.sees(
            &context(PLAIN, Actor::Person),
            "https://example.org/member/1"
        ),
        Seen::Hidden
    );
}
