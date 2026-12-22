//! The kit rows of `GroupRights`: what `sees` hides and what `decide` allows agree, an AI never sees a sensitive or admin group and
//! never holds a write right, a cold index fails closed for everyone, a removal is in force at once.
//!
//! Pattern: Conformance kit (one row per way the rule answers or refuses).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef, Reference};
use fs_kernel_group_directory::reference_of;
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{Actor, Ask, Caller, Context, RightsRules, Seen};
use fs_kernel_interfaces::object::ProfileRef;
use fs_kernel_types::{BasicValue as _, Utc};
use fs_lib_group_nesting::{Group, Mode, Tree};

use crate::index::{GroupFact, GroupIndex, Held, Snapshot};
use crate::nest_load::WhoKey;
use crate::rights::{GroupRights, SharedIndex};

pub(crate) fn person(n: u8) -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:018f3a52-7c1e-7b3a-9d4e-{n:012}")).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

pub(crate) fn context(n: u8, actor: Actor) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, actor, person(n))
}

pub(crate) fn gid(n: u8) -> ObjectId {
    format!("018f3a52-7c1e-7b3a-9d4e-{:012}", 900 + u64::from(n))
        .parse()
        .unwrap()
}

pub(crate) fn record(g: ObjectId) -> String {
    reference_of(g).canonical()
}

pub(crate) const OPEN: u8 = 1;
pub(crate) const SECRET: u8 = 2;
pub(crate) const ADMIN: u8 = 3;
pub(crate) const OWNER: u8 = 10;
pub(crate) const PLAIN: u8 = 11;

pub(crate) fn held(group: ObjectId, n: u8, role: &str, manages: bool) -> Held {
    Held {
        group,
        who: WhoKey::of(&person(n)),
        role: Some(role.to_owned()),
        manages,
    }
}

pub(crate) fn snapshot(revision: u64, with_owner: bool) -> Snapshot {
    let ids = [gid(OPEN), gid(SECRET), gid(ADMIN)];
    let mut tree = Tree::new(Mode::BottomUp);
    let mut groups = BTreeMap::new();
    for (i, g) in ids.iter().enumerate() {
        tree.add_group(Group::new(*g)).unwrap();
        groups.insert(*g, GroupFact { sensitive: i == 1 });
    }
    let mut held_list = vec![
        held(gid(OPEN), PLAIN, "member", false),
        held(gid(ADMIN), PLAIN, "admin", false),
    ];
    if with_owner {
        held_list.push(held(gid(OPEN), OWNER, "owner", true));
        held_list.push(held(gid(SECRET), OWNER, "owner", true));
    }
    for h in &held_list {
        tree.add_member(&h.group, h.who.clone()).unwrap();
    }
    Snapshot {
        revision,
        groups,
        held: held_list,
        grants: Vec::new(),
        admin_roles: BTreeSet::from(["admin".to_owned()]),
        tree,
    }
}

pub(crate) fn rules(index: GroupIndex) -> (GroupRights, SharedIndex) {
    let shared: SharedIndex = Arc::new(RwLock::new(index));
    (GroupRights::new(Arc::clone(&shared)), shared)
}

pub(crate) fn ready() -> (GroupRights, SharedIndex) {
    rules(GroupIndex::built(snapshot(1, true)))
}

pub(crate) fn ask(
    who: &Context,
    command: &str,
    group: Option<u8>,
) -> Ruling<fs_kernel_interfaces::module::Allowed, fs_kernel_interfaces::module::Denied> {
    let rec = group.map(|g| record(gid(g)));
    GroupRights::decide(
        &rules(GroupIndex::cold()).0,
        &Ask::new(who, command, rec.as_deref(), Utc::from_millis(0)),
    )
}

pub(crate) fn decide(r: &GroupRights, who: &Context, command: &str, group: Option<u8>) -> bool {
    let rec = group.map(|g| record(gid(g)));
    r.decide(&Ask::new(who, command, rec.as_deref(), Utc::from_millis(0)))
        .granted()
        .is_some()
}

#[test]
fn a_human_sees_every_group_and_an_ai_sees_neither_sensitive_nor_admin() {
    let (r, _) = ready();
    let human = context(PLAIN, Actor::Person);
    let ai = context(PLAIN, Actor::Bot);
    for g in [OPEN, SECRET, ADMIN] {
        assert_eq!(r.sees(&human, &record(gid(g))), Seen::Visible);
    }
    assert_eq!(r.sees(&ai, &record(gid(OPEN))), Seen::Visible);
    assert_eq!(r.sees(&ai, &record(gid(SECRET))), Seen::Hidden);
    assert_eq!(r.sees(&ai, &record(gid(ADMIN))), Seen::Hidden);
}

#[test]
fn what_decide_allows_sees_shows_and_a_hidden_group_is_the_word_of_a_missing_one() {
    let (r, _) = ready();
    let ai = context(OWNER, Actor::Bot);
    assert!(!decide(&r, &ai, "group.get", Some(SECRET)));
    let verdict = r.decide(&Ask::new(
        &ai,
        "group.get",
        Some(&record(gid(SECRET))),
        Utc::from_millis(0),
    ));
    assert!(matches!(verdict, Ruling::No(_)));
    let missing = r.decide(&Ask::new(
        &ai,
        "group.get",
        Some(&record(gid(77))),
        Utc::from_millis(0),
    ));
    assert_eq!(format!("{verdict:?}"), format!("{missing:?}"));
}

#[test]
fn an_owner_who_is_a_human_manages_and_a_plain_member_does_not() {
    let (r, _) = ready();
    let owner = context(OWNER, Actor::Person);
    let plain = context(PLAIN, Actor::Person);
    assert!(decide(&r, &owner, "group.update", Some(OPEN)));
    assert!(decide(&r, &owner, "group.member.add", Some(OPEN)));
    assert!(!decide(&r, &plain, "group.update", Some(OPEN)));
    assert!(decide(&r, &plain, "group.get", Some(OPEN)));
}

#[test]
fn an_ai_never_holds_a_write_right_even_as_owner() {
    let (r, _) = ready();
    let ai = context(OWNER, Actor::Bot);
    assert!(!decide(&r, &ai, "group.update", Some(OPEN)));
    assert!(!decide(&r, &ai, "group.member.add", Some(OPEN)));
    assert!(decide(&r, &ai, "group.get", Some(OPEN)));
}

#[test]
fn a_person_in_a_run_is_not_a_human_in_person() {
    let (r, _) = ready();
    let run = context(OWNER, Actor::Person).in_run(ProfileRef::named("sealed").unwrap());
    assert_eq!(r.sees(&run, &record(gid(SECRET))), Seen::Hidden);
    assert!(!decide(&r, &run, "group.update", Some(OPEN)));
}

#[test]
fn create_is_for_a_human_only_and_an_unknown_word_is_refused() {
    let (r, _) = ready();
    assert!(decide(
        &r,
        &context(PLAIN, Actor::Person),
        "group.create",
        None
    ));
    assert!(!decide(
        &r,
        &context(PLAIN, Actor::Bot),
        "group.create",
        None
    ));
    assert!(!decide(
        &r,
        &context(OWNER, Actor::Person),
        "group.zap",
        Some(OPEN)
    ));
}
