//! A sensitive group with the visibility `everyone` shows its members only to members, as the contract answers
//! (`fs-kernel-group-directory`, `(Everyone, sensitive)`): the list, the effective list, the number and the groups of a person.
//!
//! Pattern: Test fixture cases (same provider and store, one handle per asking person via `as_actor`). The stranger is a HUMAN the
//! facts port knows: an asker the port does not know is not a human and does not see a sensitive group at all (`NotFound`, see `hidden`).

mod common;

use common::{Fx, draft};
use fs_group::LocalGroups;
use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{
    Error, GroupMemberships, GroupQuery, GroupRecords, MemberFilter, ParentFilter, Right,
};

/// A group with the visibility `everyone` and one plain member; returns the group and that member.
async fn group(fx: &Fx, sensitive: bool) -> (ObjectId, PersonRef) {
    let mut d = draft("Chor");
    d.sensitive = sensitive;
    let g = fx.groups.create(d).await.unwrap();
    let plain = fx.people.human("Mia Member");
    fx.groups.add_member(g.id, &plain, None).await.unwrap();
    (g.id, plain)
}

async fn count(groups: &LocalGroups) -> Option<u32> {
    let q = GroupQuery {
        text: String::new(),
        parent: ParentFilter::Any,
        member: None,
        include_deleted: false,
    };
    groups.list(&q, None, 5).await.unwrap().items[0].direct_members
}

fn forbidden<T: std::fmt::Debug>(r: &Result<T, Error>) -> bool {
    matches!(
        *r,
        Err(Error::Forbidden {
            right: Right::Read,
            ..
        })
    )
}

#[tokio::test]
async fn a_stranger_gets_no_member_list_of_a_sensitive_group() {
    let fx = Fx::new().await;
    let (g, _) = group(&fx, true).await;
    let stranger = fx.groups.as_actor(fx.people.human("Sam Stranger"));
    for filter in [
        MemberFilter::Current,
        MemberFilter::Former,
        MemberFilter::All,
    ] {
        assert!(forbidden(&stranger.members(g, filter, None, 5).await));
    }
    assert!(forbidden(&stranger.effective_members(g, None, 5).await));
}

#[tokio::test]
async fn a_stranger_gets_no_member_count_of_a_sensitive_group() {
    let fx = Fx::new().await;
    group(&fx, true).await;
    assert_eq!(
        count(&fx.groups.as_actor(fx.people.human("Sam Stranger"))).await,
        None
    );
}

#[tokio::test]
async fn a_stranger_does_not_learn_from_groups_of_that_a_person_is_in_a_sensitive_group() {
    let fx = Fx::new().await;
    let (_, plain) = group(&fx, true).await;
    let stranger = fx.groups.as_actor(fx.people.human("Sam Stranger"));
    assert_eq!(stranger.groups_of(&plain).await.unwrap().len(), 0);
}

#[tokio::test]
async fn a_member_sees_list_count_and_groups_of_a_sensitive_group() {
    let fx = Fx::new().await;
    let (g, plain) = group(&fx, true).await;
    let member = fx.groups.as_actor(plain.clone());
    let list = member
        .members(g, MemberFilter::Current, None, 5)
        .await
        .unwrap();
    assert_eq!(list.items.len(), 2);
    let effective = member.effective_members(g, None, 5).await.unwrap();
    assert_eq!(effective.items.len(), 2);
    assert_eq!(count(&member).await, Some(2));
    assert_eq!(member.groups_of(&fx.me).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_group_that_is_not_sensitive_stays_open_with_everyone() {
    let fx = Fx::new().await;
    let (g, plain) = group(&fx, false).await;
    let stranger = fx.groups.as_actor(fx.people.human("Sam Stranger"));
    let list = stranger
        .members(g, MemberFilter::Current, None, 5)
        .await
        .unwrap();
    assert_eq!(list.items.len(), 2);
    assert_eq!(count(&stranger).await, Some(2));
    assert_eq!(stranger.groups_of(&plain).await.unwrap().len(), 1);
}

#[tokio::test]
async fn create_with_sensitive_and_everyone_still_succeeds() {
    let fx = Fx::new().await;
    let (g, _) = group(&fx, true).await;
    let stored = fx.groups.get(g).await.unwrap().unwrap();
    assert!(stored.sensitive);
    assert_eq!(
        stored.visibility,
        fs_kernel_group_directory::groups::Visibility::Everyone
    );
}
