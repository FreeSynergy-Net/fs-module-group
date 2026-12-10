//! The group module over the SOCKET against the REAL person service (S4 of the review of G5, T1 of G6): the real
//! person service (in the process of the test) and the REAL binary of this module (a child process that finds the person service the way
//! the system does, over `XDG_RUNTIME_DIR`); a client speaks fs-rpc. The names of the members come from the person
//! service, not from a `FakePeople`.
//!
//! Pattern: Scenario test (given the two services in a temporary folder, when a person makes a profile and the owner makes a group
//! and adds her, then the member list shows her real display name; then she leaves, and the group goes to the trash and back).
#![cfg(unix)]

mod wire;

use tokio::task::LocalSet;
use wire::{Services, Wire, field};

const ROWS: &str = "rows@1.0.0";

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("fs").tempdir().unwrap()
}

#[test]
#[ignore = "the shipped service now asks the command person.facts, but the real person service used here does not serve it yet (card N-2s of the person module, C3): its answer is unknown-command, so fail closed and nobody is added; enable when the person module with person.facts is pinned"]
fn a_group_lives_over_the_socket_with_the_real_names_of_the_person_service() {
    let d = dir();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, async {
        let services = Services::start(d.path()).await;
        let people = Wire::open(&services.person).await;
        // "me" is the anchor; the profile that describes her carries her name.
        let me = people
            .invoke(
                "person.profile.create",
                "",
                &[("name", "Mia Owner"), ("describes", "me")],
            )
            .await;
        assert!(!me.failed, "{me:?}");
        let groups = Wire::open(&services.group).await;

        // The person service knows a profile; its id is all the group service gets.
        let ana = people
            .invoke("person.profile.create", "", &[("name", "Ana Real")])
            .await;
        assert!(!ana.failed, "{ana:?}");
        assert!(ana.record.starts_with("urn:uuid:"), "{ana:?}");

        let made = groups
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(made.text, "group-created");
        let gid = made.record;

        let added = groups
            .invoke(
                "group.member.add",
                "",
                &[("group", &gid), ("person", &ana.record)],
            )
            .await;
        assert!(!added.failed, "{added:?}");
        assert_eq!(added.text, "member-added");

        // The list shows the display name of the person service: Ana as a member, the owner next to her.
        let scope = format!("members?group={gid}");
        let rows = groups.page(ROWS, &scope).await;
        assert_eq!(rows.len(), 2, "{rows:?}");
        let ana_row = rows
            .iter()
            .find(|r| field(r, "person") == Some("Ana Real"))
            .unwrap_or_else(|| panic!("no Ana Real in {rows:?}"));
        assert_eq!(field(ana_row, "role"), Some("member"));
        let owner = rows
            .iter()
            .find(|r| field(r, "role") == Some("owner"))
            .unwrap();
        // FINDING (card): the owner is the anchor "me", which has no label in the person service (only the profile that describes her
        // has one), so her row shows the id of the anchor, not a name. Pinned as it is; the cure is in the person service or `PersonNames`.
        assert!(field(owner, "person").is_some_and(|n| !n.is_empty()));
        let listed = groups
            .invoke("group.member.list", "", &[("group", &gid)])
            .await;
        assert_eq!(listed.text, "member-list:2", "{listed:?}");

        // Leaving: the row stays as a former member.
        let left = groups.invoke("group.member.remove", &ana_row.0, &[]).await;
        assert!(!left.failed, "{left:?}");
        assert_eq!(groups.page(ROWS, &scope).await.len(), 1);
        let former = groups.page(ROWS, &format!("{scope}&filter=former")).await;
        assert_eq!(former.len(), 1, "{former:?}");
        assert_eq!(field(&former[0], "person"), Some("Ana Real"));

        // The trash and back.
        let gone = groups.invoke("group.delete", &gid, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert_eq!(gone.text, "group-deleted");
        assert_eq!(groups.page(ROWS, "groups").await.len(), 0);
        let back = groups.invoke("group.restore", &gid, &[]).await;
        assert!(!back.failed, "{back:?}");
        assert_eq!(back.text, "group-restored");
        let shown = groups.page(ROWS, "groups").await;
        assert_eq!(shown.len(), 1);
        assert_eq!(field(&shown[0], "name"), Some("Garden club"));

        // Counter-proof: a person the person service does not know is not added (nothing is made up); the group is unchanged.
        let stranger = "urn:uuid:11111111-2222-4333-8444-555555555555";
        let refused = groups
            .invoke(
                "group.member.add",
                "",
                &[("group", &gid), ("person", stranger)],
            )
            .await;
        assert!(refused.failed, "{refused:?}");
        assert_eq!(groups.page(ROWS, &scope).await.len(), 1, "only the owner");

        drop((people, groups));
        services.stop().await;
    });
}
