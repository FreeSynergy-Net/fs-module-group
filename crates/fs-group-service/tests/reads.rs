//! The reads of the module over a real `LocalGroups`: `group.get`, `group.list`, `group.search`, `group.member.list`, the forms
//! `rows` and `single-record`. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test (given groups, when a person asks, then the answer and the page agree).

mod common;

use common::{Fx, invoke, page, text};
use fs_kernel_group_directory::groups::{GroupRecords, Visibility};
use fs_kernel_interfaces::object::Keyed as _;

const ROWS: &str = "rows@1.0.0";
const RECORD: &str = "single-record@1.2.0";

#[tokio::test]
async fn an_empty_store_has_no_rows_and_the_reads_say_zero() {
    let fx = Fx::new().await;
    let first = page(&fx.core, &fx.me, ROWS, "groups").await.unwrap();
    assert_eq!(first.records.len(), 0);
    let listed = invoke(&fx.core, &fx.me, "group.list", "", &[])
        .await
        .unwrap();
    assert_eq!(
        (listed.record.as_str(), listed.text.as_str()),
        ("groups", "group-list:0")
    );
    let found = invoke(&fx.core, &fx.me, "group.search", "", &[("text", "x")])
        .await
        .unwrap();
    assert_eq!(found.text, "group-search:0");
    let gone = invoke(
        &fx.core,
        &fx.me,
        "group.get",
        "",
        &[("id", "urn:uuid:00000000-0000-4000-8000-000000000000")],
    )
    .await;
    assert_eq!(gone.unwrap_err().kind().key(), "unknown-record");
}

#[tokio::test]
async fn a_created_group_is_listed_found_searched_and_shown_whole() {
    let fx = Fx::new().await;
    let g = fx.make("Garden club", Visibility::Everyone).await;
    let id = fs_group_service::record_id(g.id);
    let rows = page(&fx.core, &fx.me, ROWS, "groups")
        .await
        .unwrap()
        .records;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].id.as_str(),
            text(&rows[0], "name"),
            text(&rows[0], "kind")
        ),
        (id.as_str(), Some("Garden club"), Some("Team"))
    );
    assert_eq!(
        text(&rows[0], "members"),
        Some("1"),
        "the owner is the first member"
    );
    let got = invoke(&fx.core, &fx.me, "group.get", &id, &[])
        .await
        .unwrap();
    assert_eq!(
        (got.record.as_str(), got.text.as_str()),
        (id.as_str(), "group-found")
    );
    let hit = invoke(&fx.core, &fx.me, "group.search", "", &[("text", "garden")])
        .await
        .unwrap();
    assert_eq!(
        (hit.record.as_str(), hit.text.as_str()),
        ("groups?text=garden", "group-search:1")
    );
    let none = page(&fx.core, &fx.me, ROWS, "groups?text=zzz")
        .await
        .unwrap();
    assert!(none.records.is_empty(), "the text filter filters");
    let whole = page(&fx.core, &fx.me, RECORD, &id).await.unwrap();
    assert_eq!(whole.total, Some(1));
    assert_eq!(
        (
            text(&whole.records[0], "name"),
            text(&whole.records[0], "members")
        ),
        (Some("Garden club"), Some("1"))
    );
}

#[tokio::test]
async fn the_trash_is_out_by_default_and_in_with_include_or_only() {
    let fx = Fx::new().await;
    let keep = fx.make("Keep", Visibility::Everyone).await;
    let gone = fx.make("Gone", Visibility::Everyone).await;
    fx.groups.delete(gone.id, gone.revision).await.unwrap();
    let names = |p: fs_kernel_interfaces::module::Page| -> Vec<String> {
        p.records
            .iter()
            .map(|r| text(r, "name").unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        names(page(&fx.core, &fx.me, ROWS, "groups").await.unwrap()),
        ["Keep"]
    );
    assert_eq!(
        names(
            page(&fx.core, &fx.me, ROWS, "groups?trash=include")
                .await
                .unwrap()
        ),
        ["Gone", "Keep"]
    );
    let only = page(&fx.core, &fx.me, ROWS, "groups?trash=only")
        .await
        .unwrap();
    assert_eq!(names(only.clone()), ["Gone"]);
    assert_eq!(text(&only.records[0], "state"), Some("trash"));
    let bad = invoke(&fx.core, &fx.me, "group.list", "", &[("trash", "maybe")]).await;
    assert_eq!(bad.unwrap_err().kind().key(), "bad-arguments");
    let in_trash = invoke(
        &fx.core,
        &fx.me,
        "group.get",
        &fs_group_service::record_id(gone.id),
        &[],
    )
    .await;
    assert_eq!(
        in_trash.unwrap_err().kind().key(),
        "unknown-record",
        "a group in the trash is not found"
    );
    let _ = keep;
}

#[tokio::test]
async fn members_show_the_name_of_the_person_read_now_and_never_stored() {
    let fx = Fx::new().await;
    let g = fx.make("Club", Visibility::Everyone).await;
    let ana = fx.people.human("Ana Member");
    fx.groups.add_member(g.id, &ana, None).await.unwrap();
    let scope = format!("members?group={}", fs_group_service::record_id(g.id));
    let rows = page(&fx.core, &fx.me, ROWS, &scope).await.unwrap().records;
    let mut shown: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (text(r, "person").unwrap(), text(r, "role").unwrap()))
        .collect();
    shown.sort_unstable();
    assert_eq!(shown, [("Ana Member", "member"), ("Mia Owner", "owner")]);
    // The name is the one of the port NOW: it changes with the people book, nothing was copied into the rows of the group.
    fx.people.insert(fx.me.clone(), "Mia Renamed", Some(false));
    let rows = page(&fx.core, &fx.me, ROWS, &scope).await.unwrap().records;
    assert!(
        rows.iter()
            .any(|r| text(r, "person") == Some("Mia Renamed")),
        "{rows:?}"
    );
    let listed = invoke(
        &fx.core,
        &fx.me,
        "group.member.list",
        "",
        &[("group", &fs_group_service::record_id(g.id))],
    )
    .await
    .unwrap();
    assert_eq!(
        (listed.record.as_str(), listed.text.as_str()),
        (
            format!("{}&filter=current", scope.replace(':', "%3A")).as_str(),
            "member-list:2"
        )
    );
    // A former member: she leaves, `until` is set, she is listed only under `former`.
    let m = fx
        .groups
        .members(
            g.id,
            fs_kernel_group_directory::groups::MemberFilter::Current,
            None,
            10,
        )
        .await
        .unwrap()
        .items;
    let ana_row = m.iter().find(|m| m.person == ana).unwrap();
    fx.groups
        .remove_member(ana_row.id, ana_row.revision)
        .await
        .unwrap();
    let former = page(&fx.core, &fx.me, ROWS, &format!("{scope}&filter=former"))
        .await
        .unwrap()
        .records;
    assert_eq!(former.len(), 1);
    assert!(text(&former[0], "until").is_some());
}

use fs_kernel_group_directory::groups::GroupMemberships;

#[tokio::test]
async fn every_request_is_asked_as_its_own_person_even_when_they_meet() {
    let fx = Fx::new().await;
    let g = fx.make("Closed", Visibility::Members).await;
    let stranger = fx.people.human("Sam Stranger");
    let scope = format!("members?group={}", fs_group_service::record_id(g.id));
    // Many requests of the owner and of a stranger at the same time: the owner always sees, the stranger never does.
    let whos: Vec<_> = (0..16)
        .map(|n| {
            if n % 2 == 0 {
                fx.me.clone()
            } else {
                stranger.clone()
            }
        })
        .collect();
    let asks: Vec<_> = whos
        .iter()
        .map(|who| page(&fx.core, who, ROWS, &scope))
        .collect();
    for (n, got) in futures_join(asks).await.into_iter().enumerate() {
        if n % 2 == 0 {
            assert_eq!(got.unwrap().records.len(), 1, "the owner sees the member");
        } else {
            assert_eq!(
                got.unwrap_err().kind().key(),
                "forbidden",
                "the stranger is refused, request {n}"
            );
        }
    }
}

/// Poll all of them together on one task (no extra crate): they interleave at every await.
async fn futures_join<F: std::future::Future>(all: Vec<F>) -> Vec<F::Output> {
    let mut pinned: Vec<_> = all.into_iter().map(|f| Box::pin(f)).collect();
    let mut out: Vec<Option<F::Output>> = pinned.iter().map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut pending = false;
        for (f, o) in pinned.iter_mut().zip(out.iter_mut()) {
            if o.is_none() {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(v) => *o = Some(v),
                    std::task::Poll::Pending => pending = true,
                }
            }
        }
        if pending {
            std::task::Poll::Pending
        } else {
            std::task::Poll::Ready(())
        }
    })
    .await;
    out.into_iter().map(Option::unwrap).collect()
}
