//! The kit rows of `GroupIndex`: cold fails closed for everyone, a removal is in force at once, a newer head makes the index cold.
//!
//! Pattern: Conformance kit (one row per way the index answers or refuses).

use std::collections::{BTreeMap, BTreeSet};

use fs_kernel_group_directory::groups::Right;
use fs_kernel_group_directory::groups::shared::{
    BasicValue as _, ObjectId, PersonArt, PersonRef, Reference,
};
use fs_lib_group_nesting::{Group, Mode, Tree};

use crate::index::{Answer, GrantFact, GroupFact, GroupIndex, Held, Snapshot};
use crate::nest_load::WhoKey;

fn who(n: u8) -> WhoKey {
    let id = Reference::parse(&format!("urn:uuid:018f3a52-7c1e-7b3a-9d4e-{n:012}")).unwrap();
    WhoKey::of(&PersonRef {
        id,
        art: PersonArt::Person,
        abzug: None,
    })
}

fn gid() -> ObjectId {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("018f3a52-7c1e-7b3a-9d4e-{n:012}").parse().unwrap()
}

fn words(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|w| (*w).to_owned()).collect()
}

struct World {
    open: ObjectId,
    secret: ObjectId,
    admin: ObjectId,
    holder: ObjectId,
}

fn snapshot(revision: u64, held: Vec<Held>, grants: Vec<GrantFact>, w: &World) -> Snapshot {
    let mut tree = Tree::new(Mode::BottomUp);
    for g in [w.open, w.secret, w.admin, w.holder] {
        tree.add_group(Group::new(g)).unwrap();
    }
    for h in &held {
        tree.add_member(&h.group, h.who.clone()).unwrap();
    }
    let mut groups = BTreeMap::new();
    groups.insert(w.open, GroupFact { sensitive: false });
    groups.insert(w.secret, GroupFact { sensitive: true });
    groups.insert(w.admin, GroupFact { sensitive: false });
    groups.insert(w.holder, GroupFact { sensitive: false });
    Snapshot {
        revision,
        groups,
        held,
        grants,
        admin_roles: words(&["admin"]),
        tree,
    }
}

fn world() -> World {
    World {
        open: gid(),
        secret: gid(),
        admin: gid(),
        holder: gid(),
    }
}

fn member(group: ObjectId, n: u8, role: Option<&str>) -> Held {
    Held {
        group,
        who: who(n),
        role: role.map(str::to_owned),
        manages: matches!(role, Some("owner" | "manager")),
    }
}

#[test]
fn a_cold_index_answers_unavailable_to_everyone() {
    let w = world();
    let cold = GroupIndex::cold();
    for human in [true, false] {
        assert_eq!(cold.hidden(human, w.open), Answer::Unavailable);
    }
    assert_eq!(
        cold.holds(&who(1), Some(false), w.open, Right::Read),
        Answer::Unavailable
    );
    assert!(!cold.is_ready());
}

#[test]
fn a_non_human_does_not_see_a_sensitive_group_or_an_admin_group_and_a_human_does() {
    let w = world();
    let index = GroupIndex::built(snapshot(
        1,
        vec![member(w.admin, 1, Some("admin"))],
        vec![],
        &w,
    ));
    assert_eq!(index.hidden(false, w.secret), Answer::Ready(true));
    assert_eq!(index.hidden(false, w.admin), Answer::Ready(true));
    assert_eq!(index.hidden(false, w.open), Answer::Ready(false));
    assert_eq!(index.hidden(true, w.secret), Answer::Ready(false));
    assert_eq!(index.hidden(true, w.admin), Answer::Ready(false));
}

#[test]
fn a_group_the_index_does_not_know_is_hidden_from_everyone() {
    let w = world();
    let index = GroupIndex::built(snapshot(1, vec![], vec![], &w));
    let gone = gid();
    for human in [true, false] {
        assert_eq!(index.hidden(human, gone), Answer::Ready(true));
    }
}

#[test]
fn owner_and_manager_hold_every_right_a_member_only_reads() {
    let w = world();
    let held = vec![
        member(w.open, 1, Some("owner")),
        member(w.open, 2, Some("manager")),
        member(w.open, 3, Some("member")),
        member(w.open, 4, None),
    ];
    let index = GroupIndex::built(snapshot(1, held, vec![], &w));
    for n in [1, 2] {
        assert_eq!(
            index.holds(&who(n), Some(false), w.open, Right::Manage),
            Answer::Ready(true)
        );
    }
    for n in [3, 4] {
        assert_eq!(
            index.holds(&who(n), Some(false), w.open, Right::Manage),
            Answer::Ready(false)
        );
        assert_eq!(
            index.holds(&who(n), Some(false), w.open, Right::Read),
            Answer::Ready(false)
        );
    }
}

#[test]
fn a_grant_to_a_person_or_through_a_holder_group_gives_the_right_it_covers() {
    let w = world();
    let held = vec![member(w.holder, 5, None)];
    let grants = vec![
        GrantFact {
            group: w.open,
            right: Right::AddMembers,
            person: Some(who(6)),
            holder_group: None,
        },
        GrantFact {
            group: w.open,
            right: Right::RemoveMembers,
            person: None,
            holder_group: Some(w.holder),
        },
    ];
    let index = GroupIndex::built(snapshot(1, held, grants, &w));
    assert_eq!(
        index.holds(&who(6), Some(false), w.open, Right::AddMembers),
        Answer::Ready(true)
    );
    assert_eq!(
        index.holds(&who(6), Some(false), w.open, Right::Manage),
        Answer::Ready(false)
    );
    assert_eq!(
        index.holds(&who(5), Some(false), w.open, Right::RemoveMembers),
        Answer::Ready(true)
    );
    assert_eq!(
        index.holds(&who(7), Some(false), w.open, Right::RemoveMembers),
        Answer::Ready(false)
    );
}

#[test]
fn an_ai_or_an_unknown_person_holds_no_write_right_and_no_right_at_a_sensitive_group() {
    let w = world();
    let held = vec![
        member(w.open, 1, Some("owner")),
        member(w.secret, 1, Some("owner")),
    ];
    let index = GroupIndex::built(snapshot(1, held, vec![], &w));
    for agent in [Some(true), None] {
        assert_eq!(
            index.holds(&who(1), agent, w.open, Right::Manage),
            Answer::Ready(false)
        );
        assert_eq!(
            index.holds(&who(1), agent, w.secret, Right::Read),
            Answer::Ready(false)
        );
        assert_eq!(
            index.holds(&who(1), agent, w.open, Right::Read),
            Answer::Ready(true)
        );
    }
}

#[test]
fn a_removal_is_in_force_in_the_next_index_and_a_newer_head_makes_the_index_cold() {
    let w = world();
    let first = GroupIndex::built(snapshot(
        1,
        vec![member(w.open, 1, Some("owner"))],
        vec![],
        &w,
    ));
    assert_eq!(
        first.holds(&who(1), Some(false), w.open, Right::Manage),
        Answer::Ready(true)
    );
    // the writer replaces the snapshot in the same step as the store write, before it replies
    let mut second = GroupIndex::built(snapshot(2, vec![], vec![], &w));
    assert_eq!(
        second.holds(&who(1), Some(false), w.open, Right::Manage),
        Answer::Ready(false)
    );
    second.verify(2);
    assert!(second.is_ready());
    second.verify(3);
    assert!(!second.is_ready());
    assert_eq!(second.hidden(true, w.open), Answer::Unavailable);
}

/// Parity with the old per-request rule: the snapshot of a real store gives the same yes and no as `holding::decide`.
#[tokio::test]
async fn the_snapshot_of_a_real_store_answers_like_the_rights_rule() {
    use fs_kernel_group_directory::groups::{GroupMemberships, GroupRecords, GroupRights};

    use crate::index_load::{snapshot, stamp};
    use crate::test_fx::{Fx, draft};

    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let keeper = fx.people.human("Kim Keeper");
    let plain = fx.people.human("Pat Plain");
    fx.groups
        .grant(g.id, &keeper, Right::AddMembers)
        .await
        .unwrap();
    fx.groups.add_member(g.id, &plain, None).await.unwrap();
    let c = fx.groups.store().read().await;
    let index = GroupIndex::built(
        snapshot(
            &c,
            stamp(&c).await.unwrap(),
            fx.groups.depth,
            fx.groups.roles.as_ref(),
        )
        .await
        .unwrap(),
    );
    for person in [&fx.me, &keeper, &plain] {
        for right in [
            Right::Read,
            Right::AddMembers,
            Right::RemoveMembers,
            Right::Manage,
        ] {
            let old = crate::holding::decide(&c, g.id, person, right)
                .await
                .unwrap()
                .allowed;
            let new = index.holds(&WhoKey::of(person), Some(false), g.id, right);
            assert_eq!(new, Answer::Ready(old), "{person:?} {right:?}");
        }
    }
    assert_eq!(index.hidden(false, g.id), Answer::Ready(false));
}
