//! The group list filtered by a member says "she is in this group" only where the asker may see the members, or asks
//! about herself; the filter means the person (id and art), and pages stay whole when groups are left out.
//!
//! Pattern: Test fixture cases (same provider and store, one handle per asking person via `as_actor`).

mod common;

use common::{Fx, draft};
use fs_group::LocalGroups;
use fs_kernel_group_directory::groups::shared::{PersonArt, PersonRef, Place};
use fs_kernel_group_directory::groups::{
    GroupMemberships, GroupQuery, GroupRecords, ParentFilter, Visibility,
};
use fs_kernel_group_directory::person;

/// A group of this name and kind of visibility with `p` as a plain member.
async fn group(fx: &Fx, name: &str, visibility: Visibility, sensitive: bool, p: &PersonRef) {
    let mut d = draft(name);
    d.visibility = visibility;
    d.sensitive = sensitive;
    let g = fx.groups.create(d).await.unwrap();
    fx.groups.add_member(g.id, p, None).await.unwrap();
}

/// `p` in one group of each kind.
async fn four(fx: &Fx) -> PersonRef {
    let p = fx.people.human("Pia Person");
    group(fx, "Managers", Visibility::Managers, false, &p).await;
    group(fx, "Members", Visibility::Members, false, &p).await;
    group(fx, "Open", Visibility::Everyone, false, &p).await;
    group(fx, "Sensitive", Visibility::Everyone, true, &p).await;
    p
}

async fn page(
    groups: &LocalGroups,
    p: &PersonRef,
    after: Option<&Place>,
    size: usize,
) -> (Vec<String>, Option<Place>) {
    let q = GroupQuery {
        text: String::new(),
        parent: ParentFilter::Any,
        member: Some(p.clone()),
        include_deleted: false,
    };
    let page = groups.list(&q, after, size).await.unwrap();
    (page.items.into_iter().map(|g| g.name).collect(), page.next)
}

#[tokio::test]
async fn a_stranger_learns_only_of_the_open_group() {
    let fx = Fx::new().await;
    let p = four(&fx).await;
    let stranger = fx.groups.as_actor(person(2));
    assert_eq!(page(&stranger, &p, None, 10).await.0, ["Open"]);
}

#[tokio::test]
async fn a_person_asking_about_herself_gets_all_her_groups() {
    let fx = Fx::new().await;
    let p = four(&fx).await;
    let own = fx.groups.as_actor(p.clone());
    assert_eq!(
        page(&own, &p, None, 10).await.0,
        ["Managers", "Members", "Open", "Sensitive"]
    );
}

#[tokio::test]
async fn an_asker_who_may_see_the_members_gets_the_group() {
    let fx = Fx::new().await;
    let p = four(&fx).await;
    assert_eq!(
        page(&fx.groups, &p, None, 10).await.0,
        ["Managers", "Members", "Open", "Sensitive"]
    );
}

#[tokio::test]
async fn pages_stay_full_and_the_cursor_true_when_groups_are_left_out() {
    let fx = Fx::new().await;
    let p = fx.people.human("Pia Person");
    for (name, visibility) in [
        ("a", Visibility::Everyone),
        ("b", Visibility::Members),
        ("c", Visibility::Everyone),
        ("d", Visibility::Members),
        ("e", Visibility::Everyone),
        ("f", Visibility::Members),
    ] {
        group(&fx, name, visibility, false, &p).await;
    }
    let stranger = fx.groups.as_actor(person(2));
    let (first, next) = page(&stranger, &p, None, 2).await;
    assert_eq!(first, ["a", "c"]);
    let (second, end) = page(&stranger, &p, next.as_ref(), 2).await;
    assert_eq!(second, ["e"]);
    assert!(end.is_none());
    // Only a hidden group is left after "e": a full page must not promise more.
    let (all, end) = page(&stranger, &p, None, 3).await;
    assert_eq!(all, ["a", "c", "e"]);
    assert!(end.is_none());
}

#[tokio::test]
async fn the_same_id_with_another_art_is_not_that_member() {
    let fx = Fx::new().await;
    let p = four(&fx).await;
    let mut other = p.clone();
    other.art = if p.art == PersonArt::Person {
        PersonArt::Profile
    } else {
        PersonArt::Person
    };
    assert_eq!(page(&fx.groups, &other, None, 10).await.0.len(), 0);
}
