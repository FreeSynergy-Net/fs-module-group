//! Cases of `GroupMemberships` over time: former members count in no rule, the numbers that order the pages, the members of
//! a trashed group that are hidden and come back (the part of the contract's rules that only a storage can get wrong).
//!
//! Pattern: Scenario tests (given memberships over time, when members leave, groups go to the trash and come back, then the numbers and the lists are right).

// Short names for the group, person, membership and connection of a case read better than long ones.
#![allow(clippy::many_single_char_names)]

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::shared::Revision;
use fs_kernel_group_directory::groups::{Error, GroupMemberships, GroupRecords, MemberFilter};

async fn current(fx: &Fx, g: fs_kernel_group_directory::groups::shared::ObjectId) -> usize {
    fx.groups
        .members(g, MemberFilter::Current, None, 100)
        .await
        .unwrap()
        .items
        .len()
}

#[tokio::test]
async fn former_members_count_in_no_rule_and_joining_again_is_a_new_row() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia");
    let m = fx.groups.add_member(g.id, &p, None).await.unwrap();
    fx.groups.remove_member(m.id, m.revision).await.unwrap();
    assert_eq!(current(&fx, g.id).await, 1);
    let again = fx.groups.add_member(g.id, &p, None).await.unwrap();
    assert_ne!(again.id, m.id);
    assert_eq!(
        fx.groups
            .members(g.id, MemberFilter::All, None, 10)
            .await
            .unwrap()
            .items
            .len(),
        3
    );
    let eff = fx
        .groups
        .effective_members(g.id, None, 10)
        .await
        .unwrap()
        .items;
    assert_eq!(eff.len(), 2, "each current person once");
    let e = fx.groups.set_role(m.id, Revision(2), None).await.err();
    assert!(
        matches!(e, Some(Error::NotFound(_))),
        "an ended membership is not changed: {e:?}"
    );
}

#[tokio::test]
async fn the_numbers_order_the_pages_and_are_never_used_twice() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let mut ids = Vec::new();
    for i in 0..4 {
        let p = fx.people.human(&format!("P{i}"));
        ids.push(fx.groups.add_member(g.id, &p, None).await.unwrap().id);
    }
    // The clock never moved: every `since` is the same millisecond, the order is still the order of joining.
    let first = fx
        .groups
        .members(g.id, MemberFilter::All, None, 2)
        .await
        .unwrap();
    let second = fx
        .groups
        .members(g.id, MemberFilter::All, first.next.as_ref(), 2)
        .await
        .unwrap();
    let third = fx
        .groups
        .members(g.id, MemberFilter::All, second.next.as_ref(), 2)
        .await
        .unwrap();
    let got: Vec<_> = [first.items, second.items, third.items]
        .concat()
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(got[1..], ids[..], "owner first, then the four in order");
    assert!(third.next.is_none());
    // The one who left and joined again gets a new, higher number.
    let m = fx
        .groups
        .add_member(g.id, &fx.people.human("Z"), None)
        .await
        .unwrap();
    fx.groups.remove_member(m.id, m.revision).await.unwrap();
    let z = fx.people.human("Z2");
    let n = fx.groups.add_member(g.id, &z, None).await.unwrap();
    let all = fx
        .groups
        .members(g.id, MemberFilter::All, None, 20)
        .await
        .unwrap()
        .items;
    assert_eq!(all.last().map(|x| x.id), Some(n.id));
}

#[tokio::test]
async fn the_memberships_of_a_trashed_group_are_hidden_and_come_back_with_it() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia");
    let m = fx.groups.add_member(g.id, &p, None).await.unwrap();
    fx.groups.delete(g.id, g.revision).await.unwrap();
    assert!(matches!(
        fx.groups
            .members(g.id, MemberFilter::All, None, 5)
            .await
            .err(),
        Some(Error::NotFound(_))
    ));
    assert!(
        fx.groups.groups_of(&p).await.unwrap().is_empty(),
        "hidden when read through the person"
    );
    let e = fx.groups.remove_member(m.id, m.revision).await.err();
    assert!(matches!(e, Some(Error::NotFound(_))), "{e:?}");
    let e = fx
        .groups
        .add_member(g.id, &fx.people.human("Q"), None)
        .await
        .err();
    assert!(matches!(e, Some(Error::NotFound(_))), "{e:?}");
    fx.groups.restore(g.id).await.unwrap();
    assert_eq!(current(&fx, g.id).await, 2);
    assert_eq!(fx.groups.groups_of(&p).await.unwrap().len(), 1);
}
