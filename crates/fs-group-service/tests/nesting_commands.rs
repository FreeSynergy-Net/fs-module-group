//! The commands on the edges between groups, part one: the edge, the effect, the lists, the refusals, the tree and the effective
//! members.
//!
//! Pattern: Scenario test over a real in-memory store (each test names what a wrong implementation would get wrong). The rights are
//! the contract's, asked by the provider as the person of the request; here the door (`AllowAll`) is open on purpose.

mod common;

use common::{Fx, invoke, made_by, rows_of, text};
use fs_group_service::record_id;
use fs_kernel_group_directory::groups::{GroupRecords as _, Visibility};
use fs_kernel_interfaces::object::Keyed as _;

fn id(g: &fs_kernel_group_directory::groups::Group) -> String {
    record_id(g.id)
}

#[tokio::test]
async fn nesting_request_links_at_once_with_the_right_on_both_and_nesting_list_shows_the_edge() {
    let fx = Fx::new().await;
    let (a, b) = (
        fx.make("Team", Visibility::Everyone).await,
        fx.make("Union", Visibility::Everyone).await,
    );
    let said = invoke(
        &fx.core,
        &fx.me,
        "nesting.request",
        "",
        &[
            ("child", &id(&a)),
            ("parent", &id(&b)),
            ("mode", "top_down"),
        ],
    )
    .await
    .unwrap();
    assert_eq!(said.text, "nesting-linked");
    let listed = invoke(
        &fx.core,
        &fx.me,
        "nesting.list",
        "",
        &[("group", &id(&a)), ("side", "child")],
    )
    .await
    .unwrap();
    assert_eq!(listed.text, "nesting-list:1");
    let rows = rows_of(&fx.core, &fx.me, &listed.record).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, said.record);
    assert_eq!(text(&rows[0], "parent"), Some(id(&b).as_str()));
    assert_eq!(text(&rows[0], "mode"), Some("top_down"));
    assert!(text(&rows[0], "revision").is_some());
    // the other side sees the same edge as its child edge
    let down = invoke(
        &fx.core,
        &fx.me,
        "nesting.list",
        "",
        &[("group", &id(&b)), ("side", "parent")],
    )
    .await
    .unwrap();
    assert_eq!(down.text, "nesting-list:1");
    let none = invoke(
        &fx.core,
        &fx.me,
        "nesting.list",
        "",
        &[("group", &id(&a)), ("side", "parent")],
    )
    .await
    .unwrap();
    assert_eq!(none.text, "nesting-list:0");
}

#[tokio::test]
async fn nesting_effect_writes_nothing_and_says_the_numbers() {
    let fx = Fx::new().await;
    let (a, b) = (
        fx.make("Team", Visibility::Everyone).await,
        fx.make("Union", Visibility::Everyone).await,
    );
    let said = invoke(
        &fx.core,
        &fx.me,
        "nesting.effect",
        "",
        &[("child", &id(&a)), ("parent", &id(&b))],
    )
    .await
    .unwrap();
    assert!(said.text.starts_with("nesting-effect:"), "{}", said.text);
    let edges = invoke(
        &fx.core,
        &fx.me,
        "nesting.list",
        "",
        &[("group", &id(&a)), ("side", "child")],
    )
    .await
    .unwrap();
    assert_eq!(edges.text, "nesting-list:0", "an effect is no edge");
}

#[tokio::test]
async fn nesting_request_is_forbidden_without_the_right_and_a_hidden_group_is_not_found() {
    let fx = Fx::new().await;
    let sam = fx.people.human("Sam Stranger");
    let (s1, s2) = (
        made_by(&fx, &sam, "Sams one").await,
        made_by(&fx, &sam, "Sams two").await,
    );
    let none = invoke(
        &fx.core,
        &fx.me,
        "nesting.request",
        "",
        &[("child", &id(&s1)), ("parent", &id(&s2))],
    )
    .await
    .unwrap_err();
    assert_eq!(none.kind().key(), "forbidden", "no right on either side");
    // a sensitive group does not exist for an AI: every call that names it answers as for an id that is not there
    let secret = fx
        .groups
        .create(fs_kernel_group_directory::groups::GroupDraft {
            name: "Secret".into(),
            kind: None,
            description: None,
            default_mode: fs_kernel_group_directory::groups::NestingMode::BottomUp,
            visibility: Visibility::Members,
            sensitive: true,
            mirror: false,
        })
        .await
        .unwrap();
    let bot = fx.people.agent("Helper Bot");
    let listed = invoke(
        &fx.core,
        &bot,
        "nesting.list",
        "",
        &[("group", &id(&secret)), ("side", "child")],
    )
    .await
    .unwrap_err();
    assert_eq!(listed.kind().key(), "unknown-record");
    let mine = fx.make("Mine", Visibility::Everyone).await;
    let hidden = invoke(
        &fx.core,
        &bot,
        "nesting.effect",
        "",
        &[("child", &id(&mine)), ("parent", &id(&secret))],
    )
    .await
    .unwrap_err();
    assert_eq!(
        hidden.kind().key(),
        "unknown-record",
        "an AI is told nothing of it"
    );
}

#[tokio::test]
async fn ancestors_and_descendants_and_the_effective_members_follow_the_edges() {
    let fx = Fx::new().await;
    let (a, b, c) = (
        fx.make("Team", Visibility::Everyone).await,
        fx.make("Area", Visibility::Everyone).await,
        fx.make("Union", Visibility::Everyone).await,
    );
    for (child, parent) in [(&a, &b), (&b, &c)] {
        invoke(
            &fx.core,
            &fx.me,
            "nesting.request",
            "",
            &[("child", &id(child)), ("parent", &id(parent))],
        )
        .await
        .unwrap();
    }
    let up = invoke(
        &fx.core,
        &fx.me,
        "group.ancestors",
        "",
        &[("group", &id(&a))],
    )
    .await
    .unwrap();
    assert_eq!(up.text, "group-ancestors:2");
    let names: Vec<_> = rows_of(&fx.core, &fx.me, &up.record)
        .await
        .unwrap()
        .iter()
        .filter_map(|r| text(r, "name").map(str::to_owned))
        .collect();
    assert_eq!(names.len(), 2);
    assert!(names.contains(&"Area".to_owned()) && names.contains(&"Union".to_owned()));
    let down = invoke(
        &fx.core,
        &fx.me,
        "group.descendants",
        "",
        &[("group", &id(&c))],
    )
    .await
    .unwrap();
    assert_eq!(down.text, "group-descendants:2");
    // a person who is only a member of the team is an effective member of the union, and not a direct one
    let joe = fx.people.human("Joe Member");
    invoke(
        &fx.core,
        &fx.me,
        "group.member.add",
        "",
        &[("group", &id(&a)), ("person", &record_id_of(&joe))],
    )
    .await
    .unwrap();
    let direct = invoke(
        &fx.core,
        &fx.me,
        "group.member.list",
        "",
        &[("group", &id(&c))],
    )
    .await
    .unwrap();
    assert_eq!(
        direct.text, "member-list:1",
        "only the owner is a direct member"
    );
    let effective = invoke(
        &fx.core,
        &fx.me,
        "member.effective",
        "",
        &[("group", &id(&c))],
    )
    .await
    .unwrap();
    assert_eq!(effective.text, "member-effective:2");
    let rows = rows_of(&fx.core, &fx.me, &effective.record).await.unwrap();
    let joe_row = rows
        .iter()
        .find(|r| text(r, "who") == Some(record_id_of(&joe).as_str()))
        .expect("joe is an effective member");
    assert_eq!(text(joe_row, "origin"), Some("inherited"));
    assert_eq!(text(joe_row, "person"), Some("Joe Member"));
}

fn record_id_of(p: &fs_kernel_group_directory::groups::shared::PersonRef) -> String {
    use fs_kernel_group_directory::groups::shared::BasicValue as _;
    p.id.canonical()
}
