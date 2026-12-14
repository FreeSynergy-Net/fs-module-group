//! The commands on the edges between groups, part two: the request and its answer, the withdrawal, the mode and the removal, each
//! with the revision the caller saw.
//!
//! Pattern: Scenario test over a real in-memory store (each test names what a wrong implementation would get wrong). The rights are
//! the contract's, asked by the provider as the person of the request; here the door (`AllowAll`) is open on purpose.

mod common;

use common::{Fx, invoke, invoke_expect, made_by, rows_of, text};
use fs_group_service::record_id;
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_interfaces::object::Keyed as _;

fn id(g: &fs_kernel_group_directory::groups::Group) -> String {
    record_id(g.id)
}

#[tokio::test]
async fn a_request_waits_for_the_other_side_which_answers_with_the_revision_it_saw() {
    let fx = Fx::new().await;
    let sam = fx.people.human("Sam Stranger");
    let mine = fx.make("Mine", Visibility::Everyone).await;
    let theirs = made_by(&fx, &sam, "Theirs").await;
    let asked = invoke(
        &fx.core,
        &fx.me,
        "nesting.request",
        "",
        &[("child", &id(&mine)), ("parent", &id(&theirs))],
    )
    .await
    .unwrap();
    assert_eq!(asked.text, "nesting-requested");
    // incoming for the asked group, outgoing for the asking one; both name the same request
    let incoming = invoke(
        &fx.core,
        &sam,
        "nesting.requests",
        "",
        &[("group", &id(&theirs)), ("direction", "incoming")],
    )
    .await
    .unwrap();
    assert_eq!(incoming.text, "nesting-requests:1");
    let rows = rows_of(&fx.core, &sam, &incoming.record).await.unwrap();
    assert_eq!(text(&rows[0], "state"), Some("pending"));
    assert_eq!(text(&rows[0], "asked"), Some("parent"));
    let seen = text(&rows[0], "revision").unwrap().to_owned();
    let outgoing = invoke(
        &fx.core,
        &fx.me,
        "nesting.requests",
        "",
        &[("group", &id(&mine)), ("direction", "outgoing")],
    )
    .await
    .unwrap();
    assert_eq!(outgoing.text, "nesting-requests:1");
    // a stale revision is refused and nothing changes
    let stale = invoke_expect(
        &fx.core,
        &sam,
        "nesting.answer",
        &[("request", &asked.record), ("answer", "approve")],
        Some("999"),
    )
    .await
    .unwrap_err();
    assert_eq!(stale.kind().key(), "conflict");
    // only the asked side may answer
    let wrong = invoke_expect(
        &fx.core,
        &fx.me,
        "nesting.answer",
        &[("request", &asked.record), ("answer", "approve")],
        Some(&seen),
    )
    .await
    .unwrap_err();
    assert_eq!(wrong.kind().key(), "forbidden");
    let done = invoke_expect(
        &fx.core,
        &sam,
        "nesting.answer",
        &[("request", &asked.record), ("answer", "approve")],
        Some(&seen),
    )
    .await
    .unwrap();
    assert_eq!(done.text, "nesting-answered");
    let edge = invoke(
        &fx.core,
        &fx.me,
        "nesting.list",
        "",
        &[("group", &id(&mine)), ("side", "child")],
    )
    .await
    .unwrap();
    assert_eq!(edge.text, "nesting-list:1");
}

#[tokio::test]
async fn withdraw_needs_the_revision_and_closes_the_request() {
    let fx = Fx::new().await;
    let sam = fx.people.human("Sam Stranger");
    let mine = fx.make("Mine", Visibility::Everyone).await;
    let theirs = made_by(&fx, &sam, "Theirs").await;
    let asked = invoke(
        &fx.core,
        &fx.me,
        "nesting.request",
        "",
        &[("child", &id(&mine)), ("parent", &id(&theirs))],
    )
    .await
    .unwrap();
    let args = [("request", asked.record.as_str())];
    assert_eq!(
        invoke_expect(&fx.core, &fx.me, "nesting.withdraw", &args, None)
            .await
            .unwrap_err()
            .kind()
            .key(),
        "bad-arguments",
        "a write without the revision it saw is refused"
    );
    assert_eq!(
        invoke_expect(&fx.core, &fx.me, "nesting.withdraw", &args, Some("999"))
            .await
            .unwrap_err()
            .kind()
            .key(),
        "conflict"
    );
    let rows = rows_of(
        &fx.core,
        &fx.me,
        &format!("nesting-requests?group={}&direction=outgoing", id(&mine)),
    )
    .await
    .unwrap();
    let seen = text(&rows[0], "revision").unwrap();
    let done = invoke_expect(&fx.core, &fx.me, "nesting.withdraw", &args, Some(seen))
        .await
        .unwrap();
    assert_eq!(done.text, "nesting-withdrawn");
    let rows = rows_of(
        &fx.core,
        &fx.me,
        &format!("nesting-requests?group={}&direction=outgoing", id(&mine)),
    )
    .await
    .unwrap();
    assert_eq!(text(&rows[0], "state"), Some("withdrawn"));
}

#[tokio::test]
async fn mode_and_remove_take_the_revision_and_a_stale_one_is_a_conflict() {
    let fx = Fx::new().await;
    let (a, b) = (
        fx.make("Team", Visibility::Everyone).await,
        fx.make("Union", Visibility::Everyone).await,
    );
    let edge = invoke(
        &fx.core,
        &fx.me,
        "nesting.request",
        "",
        &[("child", &id(&a)), ("parent", &id(&b))],
    )
    .await
    .unwrap();
    let scope = format!("nestings?group={}&side=child", id(&a));
    let seen = text(
        &rows_of(&fx.core, &fx.me, &scope).await.unwrap()[0],
        "revision",
    )
    .unwrap()
    .to_owned();
    let args = [("nesting", edge.record.as_str()), ("mode", "single")];
    let stale = invoke_expect(&fx.core, &fx.me, "nesting.mode", &args, Some("999"))
        .await
        .unwrap_err();
    assert_eq!(stale.kind().key(), "conflict");
    let done = invoke_expect(&fx.core, &fx.me, "nesting.mode", &args, Some(&seen))
        .await
        .unwrap();
    assert_eq!(done.text, "nesting-linked");
    let rows = rows_of(&fx.core, &fx.me, &scope).await.unwrap();
    assert_eq!(text(&rows[0], "mode"), Some("single"));
    let moved = text(&rows[0], "revision").unwrap().to_owned();
    assert_ne!(moved, seen);
    let remove = [("nesting", edge.record.as_str())];
    let stale = invoke_expect(&fx.core, &fx.me, "nesting.remove", &remove, Some(&seen))
        .await
        .unwrap_err();
    assert_eq!(
        stale.kind().key(),
        "conflict",
        "the old revision is stale now"
    );
    let gone = invoke_expect(&fx.core, &fx.me, "nesting.remove", &remove, Some(&moved))
        .await
        .unwrap();
    assert_eq!(gone.text, "nesting-removed");
    assert_eq!(rows_of(&fx.core, &fx.me, &scope).await.unwrap().len(), 0);
}
