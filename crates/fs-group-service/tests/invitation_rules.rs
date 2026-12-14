//! The commands on invitations, part two: an address is proposed first, and what sending needs.
//!
//! Pattern: Scenario test over a real in-memory store (each test names what a wrong implementation would get wrong). The door
//! (`AllowAll`) is open on purpose: the rights are the contract's, asked by the provider as the person of the request.

mod common;

use common::{Fx, invoke, mail, rows_of, text, who};
use fs_group_service::record_id;
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_person_directory::{AddressMatch, ContactAddress, PersonLookup as _};

/// Whether the people book knows exactly one holder of `address`.
async fn known_address(fx: &Fx, address: &str) -> bool {
    let address = ContactAddress::parse(address).unwrap();
    matches!(
        fx.people.find_by_address(&address).await.unwrap(),
        AddressMatch::Found(_)
    )
}

#[tokio::test]
async fn an_address_is_proposed_first_and_never_kept_as_a_free_address() {
    let fx = Fx::new().await;
    let group = fx.make("Team", Visibility::Everyone).await;
    let g = record_id(group.id);
    // an address somebody has: that person is invited
    let known = fx.people.human("Kim Known");
    let by_address = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[("group", &g), ("address", "mailto:kim.known@example.org")],
    )
    .await
    .unwrap();
    let rows = rows_of(&fx.core, &fx.me, &format!("invitations?group={g}"))
        .await
        .unwrap();
    assert_eq!(rows[0].id, by_address.record);
    assert_eq!(text(&rows[0], "who"), Some(who(&known).as_str()));
    // an address nobody has: an entry is proposed first; with no word yet whether it is a human the contract refuses to invite
    // it (fail closed), but the entry is there as proposed, and the address is never kept as a free address
    let fresh = "mailto:new.person@example.org";
    assert!(!known_address(&fx, fresh).await);
    let said = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[("group", &g), ("address", fresh)],
    )
    .await
    .unwrap_err();
    assert!(
        said.detail()
            .contains("mark this contact as a person first"),
        "{said:?}"
    );
    assert!(
        known_address(&fx, fresh).await,
        "the person module was asked to propose an entry"
    );
    let rows = rows_of(&fx.core, &fx.me, &format!("invitations?group={g}"))
        .await
        .unwrap();
    assert_eq!(rows.len(), 1, "no invitation for a free address");
    // not both, not neither, not a bare word
    for args in [
        vec![
            ("group", g.as_str()),
            ("person", "me"),
            ("address", "mailto:a@example.org"),
        ],
        vec![("group", g.as_str())],
        vec![("group", g.as_str()), ("address", "no-scheme")],
    ] {
        let said = invoke(&fx.core, &fx.me, "invitation.send", "", &args)
            .await
            .unwrap_err();
        assert_eq!(said.kind().key(), "bad-arguments", "{args:?}");
    }
    // a person reference nobody knows cannot be proposed (she has no address): not found
    let nobody = "urn:uuid:00000000-0000-4000-8000-0000000000aa";
    let said = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[("group", &g), ("person", nobody)],
    )
    .await
    .unwrap_err();
    assert_eq!(said.kind().key(), "unknown-record");
}

#[tokio::test]
async fn sending_needs_the_right_to_add_members() {
    let fx = Fx::new().await;
    let group = fx.make("Team", Visibility::Everyone).await;
    let (joe, _ann) = (fx.people.human("Joe Invited"), fx.people.human("Ann Other"));
    let said = invoke(
        &fx.core,
        &joe,
        "invitation.send",
        "",
        &[
            ("group", &record_id(group.id)),
            ("address", &mail("Ann Other")),
        ],
    )
    .await
    .unwrap_err();
    assert_eq!(said.kind().key(), "forbidden");
    // the invitations of a group are for those who may read it (the contract's right, asked once by the provider)
    let listed = invoke(
        &fx.core,
        &joe,
        "invitation.list",
        "",
        &[("group", &record_id(group.id))],
    )
    .await
    .unwrap_err();
    assert_eq!(listed.kind().key(), "forbidden");
}
