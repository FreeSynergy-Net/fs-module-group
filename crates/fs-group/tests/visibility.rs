//! The object `Visibility` seen from outside: an asking AI does not know a sensitive group or an admin group (a group in which an
//! admin role of the role book is held), and the answer is the one for an id that does not exist.
//!
//! Pattern: Test fixture cases (one provider, a handle per asking person via `as_actor`; the role book is the people fake, data).

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{
    Error, GroupMemberships, GroupRecords, MemberFilter, Missing,
};

fn not_found_group<T: std::fmt::Debug>(r: &Result<T, Error>, id: ObjectId) -> bool {
    matches!(r, Err(Error::NotFound(Missing::Group(g))) if *g == id)
}

#[tokio::test]
async fn an_ai_does_not_know_an_admin_group_and_gets_the_answer_for_a_missing_id() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Admins")).await.unwrap();
    let boss = fx.people.human("Bea Boss");
    fx.groups
        .add_member(g.id, &boss, Some(&fx.roles.1))
        .await
        .unwrap();
    let bot = fx.groups.as_actor(fx.people.agent("Bot"));
    let missing = fs_kernel_group_directory::object_id(8_888_801);
    let hidden = bot.members(g.id, MemberFilter::Current, None, 5).await;
    let unknown = bot.members(missing, MemberFilter::Current, None, 5).await;
    assert!(not_found_group(&hidden, g.id), "{hidden:?}");
    assert!(not_found_group(&unknown, missing), "{unknown:?}");
    assert!(matches!(bot.get(g.id).await, Ok(None)));
    assert!(
        fx.groups.get(g.id).await.unwrap().is_some(),
        "a human sees it"
    );
}

#[tokio::test]
async fn a_group_without_an_admin_role_is_seen_by_an_ai() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Plain")).await.unwrap();
    let p = fx.people.human("Pat Plain");
    fx.groups
        .add_member(g.id, &p, Some(&fx.roles.0))
        .await
        .unwrap();
    let bot = fx.groups.as_actor(fx.people.agent("Bot"));
    assert!(bot.get(g.id).await.unwrap().is_some());
}
