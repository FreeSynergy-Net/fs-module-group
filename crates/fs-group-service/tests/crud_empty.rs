//! The acceptance on an EMPTY store (a fresh directory, nothing made before): the whole life of a group over the module
//! contract, as a frontend drives it: create, rename, members, role, leave, search, trash, restore.
//!
//! Pattern: Scenario test (given a module without a single record, when the owner works through the commands, then every page
//! shows exactly that and offers exactly what may be done next).
#![allow(clippy::too_many_lines)] // one story, told in order, is the point of the test

mod common;

use fs_kernel_interfaces::object::Keyed as _;
use std::sync::Arc;

use common::{AllowAll, invoke, page, text};
use fs_group::{Clock, LocalGroups};
use fs_group_service::{GroupCore, SCOPE_GROUPS};
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::BasicValue as _;

const ROWS: &str = "rows@1.0.0";
const ONE: &str = "single-record@1.2.0";

#[tokio::test]
async fn a_group_lives_its_whole_life_on_an_empty_store() {
    let dir = tempfile::tempdir().unwrap();
    let people = Arc::new(FakePeople::new());
    let me = people.human("Mia Owner");
    let groups = Arc::new(
        LocalGroups::open(
            dir.path().join("groups.db").to_str().unwrap(),
            me.clone(),
            Clock::system(),
            people.clone(),
            people.clone(),
        )
        .await
        .unwrap()
        .with_people(people.clone()),
    );
    let core = GroupCore::local(groups, people.clone(), Box::new(AllowAll));

    // Empty: no rows, and the set offers only a new group.
    let empty = page(&core, &me, ROWS, SCOPE_GROUPS).await.unwrap();
    assert_eq!(empty.records.len(), 0);
    assert_eq!(empty.may, ["group.create"]);

    // Create: the first group of the store; the answer is its id.
    let made = invoke(
        &core,
        &me,
        "group.create",
        "",
        &[("name", "Garden club"), ("kind", "Team")],
    )
    .await
    .unwrap();
    assert_eq!(made.text, "group-created");
    let gid = made.record;
    let shown = page(&core, &me, ROWS, SCOPE_GROUPS).await.unwrap();
    assert_eq!(shown.records.len(), 1);
    assert_eq!(text(&shown.records[0], "name"), Some("Garden club"));
    assert_eq!(
        shown.records[0].may,
        ["group.update", "group.delete", "group.member.add"]
    );

    // Rename: the group is named by its name (case ignored), the answer is the same id.
    let renamed = invoke(
        &core,
        &me,
        "group.update",
        "garden CLUB",
        &[("name", "Garden crew"), ("description", "Beds")],
    )
    .await
    .unwrap();
    assert_eq!(
        (renamed.record.as_str(), renamed.text.as_str()),
        (gid.as_str(), "group-updated")
    );
    let one = page(&core, &me, ONE, &gid).await.unwrap();
    assert_eq!(text(&one.records[0], "name"), Some("Garden crew"));
    assert_eq!(text(&one.records[0], "description"), Some("Beds"));
    assert_eq!(
        text(&one.records[0], "kind"),
        Some("Team"),
        "what is not given stays"
    );
    let nothing = invoke(&core, &me, "group.update", &gid, &[])
        .await
        .unwrap_err();
    assert_eq!(nothing.kind().key(), "bad-arguments");

    // Members: "me" is the owner at once; a profile joins; "me" cannot join twice.
    let members = format!("members?group={}", urlenc(&gid));
    let rows = page(&core, &me, ROWS, &members).await.unwrap();
    assert_eq!(rows.records.len(), 1);
    assert_eq!(text(&rows.records[0], "role"), Some("owner"));
    let ben = people.human("Ben Profile");
    let added = invoke(
        &core,
        &me,
        "group.member.add",
        &gid,
        &[("person", &ben.id.canonical())],
    )
    .await
    .unwrap();
    assert_eq!(added.text, "member-added");
    // "me" joins as a plain member too (the contract: another role is another row); the same role twice is refused.
    let mine = invoke(
        &core,
        &me,
        "group.member.add",
        "",
        &[("group", "Garden crew"), ("person", "me")],
    )
    .await
    .unwrap();
    let twice = invoke(
        &core,
        &me,
        "group.member.add",
        "",
        &[("group", "Garden crew"), ("person", "me")],
    )
    .await;
    assert!(twice.is_err(), "the same row twice");
    let rows = page(&core, &me, ROWS, &members).await.unwrap();
    assert_eq!(rows.records.len(), 3);
    assert!(rows.records.iter().any(|r| r.id == mine.record));
    let ben_row = rows.records.iter().find(|r| r.id == added.record).unwrap();
    assert_eq!(text(ben_row, "person"), Some("Ben Profile"));
    assert_eq!(ben_row.may, ["group.member.role", "group.member.remove"]);

    // Role: manager, then member again; the owner is never given.
    let role = invoke(
        &core,
        &me,
        "group.member.role",
        &added.record,
        &[("role", "manager")],
    )
    .await
    .unwrap();
    assert_eq!(role.text, "member-role-set");
    let rows = page(&core, &me, ROWS, &members).await.unwrap();
    let ben_row = rows.records.iter().find(|r| r.id == added.record).unwrap();
    assert_eq!(text(ben_row, "role"), Some("manager"));
    let owner = invoke(
        &core,
        &me,
        "group.member.role",
        &added.record,
        &[("role", "owner")],
    )
    .await
    .unwrap_err();
    assert_eq!(owner.status().code(), 403);
    invoke(
        &core,
        &me,
        "group.member.role",
        &added.record,
        &[("role", "member"), ("group", &gid)],
    )
    .await
    .unwrap();

    // Leave: the row stays as a former member and offers nothing.
    let left = invoke(&core, &me, "group.member.remove", &added.record, &[])
        .await
        .unwrap();
    assert_eq!(left.text, "member-removed");
    let current = page(&core, &me, ROWS, &members).await.unwrap();
    assert_eq!(current.records.len(), 2);
    let former = page(&core, &me, ROWS, &format!("{members}&filter=former"))
        .await
        .unwrap();
    assert_eq!(former.records.len(), 1);
    assert!(text(&former.records[0], "until").is_some());
    assert_eq!(former.records[0].may.len(), 0);

    // Search finds it; a text that fits nothing finds nothing.
    let found = invoke(&core, &me, "group.search", "", &[("text", "crew")])
        .await
        .unwrap();
    assert_eq!(found.text, "group-search:1");
    let none = invoke(&core, &me, "group.search", "", &[("text", "zzz")])
        .await
        .unwrap();
    assert_eq!(none.text, "group-search:0");

    // Delete: the trash holds it, with the way back and nothing else; restore brings it back.
    let gone = invoke(&core, &me, "group.delete", "Garden crew", &[])
        .await
        .unwrap();
    assert_eq!(gone.text, "group-deleted");
    assert_eq!(
        page(&core, &me, ROWS, SCOPE_GROUPS)
            .await
            .unwrap()
            .records
            .len(),
        0
    );
    let trash = page(&core, &me, ROWS, "groups?trash=only").await.unwrap();
    assert_eq!(trash.records.len(), 1);
    assert_eq!(text(&trash.records[0], "state"), Some("trash"));
    assert_eq!(trash.records[0].may, ["group.restore"]);
    let back = invoke(&core, &me, "group.restore", "Garden crew", &[])
        .await
        .unwrap();
    assert_eq!(
        (back.record.as_str(), back.text.as_str()),
        (gid.as_str(), "group-restored")
    );
    let living = page(&core, &me, ROWS, SCOPE_GROUPS).await.unwrap();
    assert_eq!(living.records.len(), 1);
    assert_eq!(
        living.records[0].may,
        ["group.update", "group.delete", "group.member.add"]
    );
}

fn urlenc(id: &str) -> String {
    form_urlencoded::byte_serialize(id.as_bytes()).collect()
}
