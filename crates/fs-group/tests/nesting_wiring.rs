//! Cases of the module's wiring of nesting that no contract rule runs: the facts rule (only a known human approves, sees a
//! sensitive group or joins; an unknown person is refused, never labelled) and the revision a mode-change request was made against.
//!
//! Pattern: Test fixture cases (one provider, one handle per asking person via `as_actor`). The contract rules (N-2b) cover who asks and who answers; these rows stay.

#![allow(clippy::many_single_char_names)]

mod common;

use common::{Fx, draft, made};
use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{
    Error, GroupMemberships, GroupNestings, GroupRecords, NestOutcome, NestingMode, NestingSide,
    RequestAnswer, Right,
};

/// Two humans: `me` owns `parent`, `other` owns `child`; `other` asks, `me` answers.
async fn asked(
    fx: &Fx,
    mode: NestingMode,
) -> (
    ObjectId,
    ObjectId,
    PersonRef,
    fs_kernel_group_directory::groups::NestingRequest,
) {
    let other = fx.people.human("Other");
    let theirs = fx.groups.as_actor(other.clone());
    let parent = made(fx, "parent").await;
    let child = theirs.create(draft("child")).await.unwrap().id;
    let Ok(NestOutcome::Requested(r)) = theirs.request_nesting(child, parent, mode).await else {
        panic!("a request")
    };
    (child, parent, other, r)
}

#[tokio::test]
async fn an_unknown_status_may_not_approve_see_a_sensitive_group_or_join() {
    let fx = Fx::new().await;
    // She was a human when she made the group (an unknown creator is refused since 0.3.2), her status is lost afterwards.
    let unknown = fx.people.human("Nobody knows");
    // approve: the unknown person owns the asked side, and still is refused (no label "AI", just no)
    let human = fx.people.human("Hana");
    let theirs = fx.groups.as_actor(human.clone());
    let parent = fx
        .groups
        .as_actor(unknown.clone())
        .create(draft("parent"))
        .await
        .unwrap()
        .id;
    let child = theirs.create(draft("child")).await.unwrap().id;
    let Ok(NestOutcome::Requested(r)) = theirs
        .request_nesting(child, parent, NestingMode::BottomUp)
        .await
    else {
        panic!("a request")
    };
    assert!(fx.people.mark(&unknown, None));
    let by_unknown = fx.groups.as_actor(unknown.clone());
    assert!(matches!(
        by_unknown
            .answer_nesting_request(r.id, r.revision, RequestAnswer::Approve)
            .await,
        Err(Error::Forbidden {
            right: Right::Manage,
            ..
        })
    ));
    // sensitive group: NotFound, never Forbidden
    let sens = fx
        .groups
        .create({
            let mut d = draft("hidden");
            d.sensitive = true;
            d
        })
        .await
        .unwrap()
        .id;
    assert!(matches!(
        by_unknown.nestings(sens, NestingSide::AsChild).await,
        Err(Error::NotFound(_))
    ));
    assert!(fx.groups.nestings(sens, NestingSide::AsChild).await.is_ok());
    // joining: an unknown person and an AI are refused, a human joins
    let g = made(&fx, "club").await;
    assert!(matches!(
        fx.groups.add_member(g, &unknown, None).await,
        Err(Error::AiStatusUnknown)
    ));
    let bot = fx.people.agent("Bot");
    assert!(matches!(
        fx.groups.add_member(g, &bot, None).await,
        Err(Error::AiNotMember { .. })
    ));
    assert!(fx.groups.add_member(g, &human, None).await.is_ok());
}

#[tokio::test]
async fn an_edge_that_was_removed_and_made_again_is_changed_for_an_old_request() {
    let fx = Fx::new().await;
    let (child, parent, other, r) = asked(&fx, NestingMode::Single).await;
    fx.groups
        .answer_nesting_request(r.id, r.revision, RequestAnswer::Approve)
        .await
        .unwrap();
    let theirs = fx.groups.as_actor(other);
    let edge = theirs
        .nestings(child, NestingSide::AsChild)
        .await
        .unwrap()
        .remove(0);
    let Ok(NestOutcome::Requested(change)) = theirs
        .change_nesting_mode(edge.id, edge.revision, NestingMode::BottomUp)
        .await
    else {
        panic!("a mode request")
    };
    theirs.remove_nesting(edge.id, edge.revision).await.unwrap();
    assert!(
        theirs
            .request_nesting(child, parent, NestingMode::Single)
            .await
            .is_ok()
    );
    let old = fx
        .groups
        .answer_nesting_request(change.id, change.revision, RequestAnswer::Approve)
        .await;
    assert!(matches!(old, Err(Error::Changed { .. })), "{old:?}");
}
