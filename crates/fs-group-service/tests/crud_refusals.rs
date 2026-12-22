//! What the write commands refuse, and why: the sample data is read only, bad words are named with their field, a name that fits
//! two groups is never guessed, a stranger may not change a group, nothing is changed by a refused call.
//!
//! Pattern: Scenario test (each test names what a wrong implementation would get wrong).

mod common;

use fs_kernel_interfaces::object::Keyed as _;
use std::sync::Arc;

use common::{Fx, invoke, page, text};
use fs_group_service::{GroupCore, SCOPE_GROUPS};
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_interfaces::module::ModuleCore as _;

const ROWS: &str = "rows@1.0.0";

async fn names(fx: &Fx) -> Vec<String> {
    let rows = page(&fx.core, &fx.me, ROWS, SCOPE_GROUPS).await.unwrap();
    rows.records
        .iter()
        .filter_map(|r| text(r, "name").map(str::to_owned))
        .collect()
}

#[tokio::test]
async fn the_sample_data_refuses_every_write_and_offers_none() {
    let sample = fs_kernel_group_directory::sample();
    let me = sample.groups.asker();
    let names: Arc<dyn fs_kernel_person_directory::PersonLookup> = sample.people.clone();
    let core = GroupCore::sample(Arc::new(sample.groups), names, Box::new(common::AllowAll));
    for (command, args) in [
        ("group.create", vec![("name", "X")]),
        (
            "group.update",
            vec![
                ("id", "urn:uuid:00000000-0000-4000-8000-000000000001"),
                ("name", "X"),
            ],
        ),
        (
            "group.delete",
            vec![("id", "urn:uuid:00000000-0000-4000-8000-000000000001")],
        ),
        (
            "group.restore",
            vec![("id", "urn:uuid:00000000-0000-4000-8000-000000000001")],
        ),
        ("group.member.add", vec![("group", "x"), ("person", "me")]),
        (
            "group.member.role",
            vec![
                (
                    "membership",
                    "urn:uuid:00000000-0000-4000-8000-000000000001",
                ),
                ("role", "manager"),
            ],
        ),
        (
            "group.member.remove",
            vec![(
                "membership",
                "urn:uuid:00000000-0000-4000-8000-000000000001",
            )],
        ),
    ] {
        let said = invoke(&core, &me, command, "", &args).await.unwrap_err();
        assert_eq!(
            (said.kind().key(), said.status().code()),
            ("forbidden", 403),
            "{command}"
        );
    }
    let rows = page(&core, &me, ROWS, SCOPE_GROUPS).await.unwrap();
    assert!(!rows.records.is_empty() && rows.may.is_empty());
    assert!(rows.records.iter().all(|r| r.may.is_empty()));
}

#[tokio::test]
async fn a_bad_word_is_named_with_its_field_and_changes_nothing() {
    let fx = Fx::new().await;
    for (args, field) in [
        (vec![("name", "  ")], "name"),
        (vec![("name", "A"), ("visibility", "all")], "visibility"),
        (vec![("name", "A"), ("mode", "sideways")], "mode"),
        (vec![("name", "A"), ("sensitive", "yes")], "sensitive"),
        (vec![("name", "A"), ("colour", "red")], "colour"),
        (vec![("name", "A"), ("name", "B")], "name"),
    ] {
        let said = invoke(&fx.core, &fx.me, "group.create", "", &args)
            .await
            .unwrap_err();
        assert_eq!(
            (said.kind().key(), said.status().code()),
            ("bad-arguments", 400),
            "{args:?}"
        );
        assert!(said.detail().starts_with(field), "{}", said.detail());
    }
    let on_a_record = invoke(
        &fx.core,
        &fx.me,
        "group.create",
        "urn:uuid:x",
        &[("name", "A")],
    )
    .await
    .unwrap_err();
    assert_eq!(on_a_record.kind().key(), "bad-arguments");
    let mut expecting = common::group_command("Create", "group.create");
    expecting.what.args = vec![fs_kernel_interfaces::module::Value::new("name", "A")];
    expecting.what.expect = fs_kernel_interfaces::module::RevisionToken::from_wire_text("1");
    let sent =
        expecting.stamped_by_connection(common::ctx(&fx.me), fs_kernel_types::Utc::from_millis(0));
    let said = fx.core.apply(&sent).await.unwrap_err();
    assert_eq!(said.kind().key(), "unsupported");
    assert!(names(&fx).await.is_empty(), "no refused call made a group");
}

#[tokio::test]
async fn a_name_that_fits_two_groups_is_refused_and_an_unknown_one_is_not_found() {
    let fx = Fx::new().await;
    fx.make("Twin", Visibility::Members).await;
    fx.make("twin", Visibility::Members).await;
    let said = invoke(&fx.core, &fx.me, "group.delete", "Twin", &[])
        .await
        .unwrap_err();
    assert_eq!((said.kind().key(), said.status().code()), ("conflict", 409));
    let said = invoke(&fx.core, &fx.me, "group.delete", "Nobody", &[])
        .await
        .unwrap_err();
    assert_eq!(
        (said.kind().key(), said.status().code()),
        ("unknown-record", 404)
    );
    let said = invoke(&fx.core, &fx.me, "group.delete", "", &[])
        .await
        .unwrap_err();
    assert_eq!(said.kind().key(), "bad-arguments");
    let said = invoke(&fx.core, &fx.me, "group.restore", "Twin", &[])
        .await
        .unwrap_err();
    assert_eq!(
        said.kind().key(),
        "unknown-record",
        "a group that is not in the trash cannot be restored by name"
    );
    assert_eq!(names(&fx).await.len(), 2, "nothing was deleted");
}

#[tokio::test]
async fn a_stranger_may_not_change_the_members_of_a_group_he_cannot_manage() {
    let fx = Fx::new().await;
    let group = fx.make("Closed", Visibility::Members).await;
    let id = fs_group_service::record_id(group.id);
    let sam = fx.people.human("Sam Stranger");
    // Card: `LocalGroups` checks no right on update/delete yet (G2, stage 1): there only `GroupRules` (the owner alone) protects.
    // The rights of the members are the provider's own (G3), so these are refused by it.
    for (command, args) in [
        ("group.member.add", vec![("person", "me")]),
        ("group.member.role", vec![("role", "manager")]),
    ] {
        let said = invoke(&fx.core, &sam, command, &id, &args)
            .await
            .unwrap_err();
        assert_ne!(said.status().code(), 200, "{command}");
        assert!(
            matches!(said.status().code(), 403 | 404),
            "{command}: {} {}",
            said.status().code(),
            said.kind().key()
        );
    }
    assert_eq!(names(&fx).await, ["Closed"]);
    // a person who is not in the person module is not made a member
    let ghost = invoke(
        &fx.core,
        &fx.me,
        "group.member.add",
        &id,
        &[("person", "urn:uuid:00000000-0000-4000-8000-0000000000ff")],
    )
    .await
    .unwrap_err();
    assert_eq!(ghost.status().code(), 404);
    let junk = invoke(
        &fx.core,
        &fx.me,
        "group.member.add",
        &id,
        &[("person", "Ben")],
    )
    .await
    .unwrap_err();
    assert_eq!(junk.kind().key(), "bad-arguments");
}
