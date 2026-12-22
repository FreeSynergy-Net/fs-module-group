//! The kit rows of the writer step: the index follows the store in the SAME step as every committed write, before the reply; a failed write
//! changes nothing; a group that turns sensitive or goes to the trash is hidden at once.
//!
//! Pattern: Conformance kit (one row per way the index must follow the store).

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{GroupPatch, GroupRecords};
use fs_kernel_group_directory::reference_of;
use fs_kernel_interfaces::module::{Actor, Caller, Context, RightsRules, Seen};
use fs_kernel_types::BasicValue as _;

use crate::test_fx::{Fx, draft};

fn context(fx: &Fx, actor: Actor) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, actor, fx.me.clone())
}

fn record(id: ObjectId) -> String {
    reference_of(id).canonical()
}

#[tokio::test]
async fn the_index_is_ready_after_open_and_knows_a_new_group_at_once() {
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let human = context(&fx, Actor::Person);
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert_eq!(rights.sees(&human, &record(g.id)), Seen::Visible);
}

#[tokio::test]
async fn a_group_that_turns_sensitive_is_hidden_from_an_ai_before_the_next_call() {
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let ai = context(&fx, Actor::Bot);
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert_eq!(rights.sees(&ai, &record(g.id)), Seen::Visible);
    let patch = GroupPatch {
        sensitive: Some(true),
        ..GroupPatch::default()
    };
    fx.groups.update(g.id, g.revision, patch).await.unwrap();
    assert_eq!(rights.sees(&ai, &record(g.id)), Seen::Hidden);
    assert_eq!(
        rights.sees(&context(&fx, Actor::Person), &record(g.id)),
        Seen::Visible
    );
}

#[tokio::test]
async fn a_group_in_the_trash_is_hidden_from_everyone_at_once() {
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    fx.groups.delete(g.id, g.revision).await.unwrap();
    for actor in [Actor::Person, Actor::Bot] {
        assert_eq!(
            rights.sees(&context(&fx, actor), &record(g.id)),
            Seen::Hidden,
            "{actor:?}"
        );
    }
}

#[tokio::test]
async fn a_failed_write_changes_nothing() {
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let ai = context(&fx, Actor::Bot);
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let renamed = GroupPatch {
        name: Some("Chor 2".into()),
        ..GroupPatch::default()
    };
    fx.groups.update(g.id, g.revision, renamed).await.unwrap();
    // The old revision is stale now: the write is refused and rolled back, so the group does NOT turn sensitive in the index.
    let sensitive = GroupPatch {
        sensitive: Some(true),
        ..GroupPatch::default()
    };
    assert!(fx.groups.update(g.id, g.revision, sensitive).await.is_err());
    assert_eq!(rights.sees(&ai, &record(g.id)), Seen::Visible);
}

#[tokio::test]
async fn two_handles_of_one_store_share_one_index() {
    let fx = Fx::new().await;
    let other = fx.groups.as_actor(fx.me.clone());
    let g = other.create(draft("Chor")).await.unwrap();
    assert_eq!(
        fx.groups
            .rights()
            .sees(&context(&fx, Actor::Person), &record(g.id)),
        Seen::Visible
    );
}

#[tokio::test]
async fn a_request_dropped_between_commit_and_refresh_leaves_the_index_cold_never_stale() {
    use std::time::Duration;
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let human = context(&fx, Actor::Person);
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert_eq!(rights.sees(&human, &record(g.id)), Seen::Visible);
    // A refresh can never finish while the test holds the gate: the request that commits is dropped by the timeout during the refresh.
    let keeper = fx.groups.store().keeper().expect("a keeper").clone();
    let held = keeper.hold().await;
    let patch = GroupPatch {
        sensitive: Some(true),
        ..GroupPatch::default()
    };
    let dropped = tokio::time::timeout(
        Duration::from_millis(300),
        fx.groups.update(g.id, g.revision, patch),
    )
    .await;
    assert!(
        dropped.is_err(),
        "the request was dropped while it waited for the refresh"
    );
    // The commit stands, the refresh never ran: the answer is cold (hidden for everyone), never the old warm Visible.
    assert_eq!(rights.sees(&human, &record(g.id)), Seen::Hidden);
    drop(held);
    // The next write refreshes the index again.
    let other = fx.groups.create(draft("Rat")).await.unwrap();
    assert_eq!(rights.sees(&human, &record(other.id)), Seen::Visible);
}

#[tokio::test]
async fn an_older_refresh_cannot_undo_a_later_go_cold() {
    use crate::index_load::{snapshot, stamp};
    use fs_lib_group_nesting::DepthLimit;
    let fx = Fx::new().await;
    let rights = fx.groups.rights();
    let human = context(&fx, Actor::Person);
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let keeper = fx.groups.store().keeper().expect("a keeper").clone();
    // Refresh A starts and reads state A ...
    let ticket_a = keeper.ticket();
    let c = fx.groups.store().read().await;
    let revision = stamp(&c).await.unwrap();
    let state_a = snapshot(&c, revision, DepthLimit::default(), fx.people.as_ref()).await;
    drop(c);
    // ... commit B calls go_cold before A replaces ...
    keeper.go_cold();
    // ... and A's replace must now leave the index cold, never put the stale warm state A back.
    keeper.finish_refresh(ticket_a, state_a);
    assert_eq!(rights.sees(&human, &record(g.id)), Seen::Hidden);
}
