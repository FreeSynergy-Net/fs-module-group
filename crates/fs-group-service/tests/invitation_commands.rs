//! The commands on invitations, one per method of the contract: send, list, mine, answer, revoke.
//!
//! Pattern: Scenario test over a real in-memory store (each test names what a wrong implementation would get wrong). The door
//! (`AllowAll`) is open on purpose: the rights are the contract's, asked by the provider as the person of the request.

mod common;

use common::{Fx, invoke, invoke_expect, mail, rows_of, text, who};
use fs_group_service::record_id;
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_interfaces::object::Keyed as _;

#[tokio::test]
async fn an_invitation_is_sent_listed_and_seen_only_by_the_person_it_is_for() {
    let fx = Fx::new().await;
    let group = fx.make("Team", Visibility::Everyone).await;
    let (joe, ann) = (fx.people.human("Joe Invited"), fx.people.human("Ann Other"));
    let sent = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[
            ("group", &record_id(group.id)),
            ("address", &mail("Joe Invited")),
        ],
    )
    .await
    .unwrap();
    assert_eq!(sent.text, "invitation-sent");
    let listed = invoke(
        &fx.core,
        &fx.me,
        "invitation.list",
        "",
        &[("group", &record_id(group.id))],
    )
    .await
    .unwrap();
    assert_eq!(listed.text, "invitation-list:1");
    let rows = rows_of(&fx.core, &fx.me, &listed.record).await.unwrap();
    assert_eq!(rows[0].id, sent.record);
    assert_eq!(text(&rows[0], "state"), Some("pending"));
    assert_eq!(text(&rows[0], "who"), Some(who(&joe).as_str()));
    // mine: the invited person sees it, nobody else does (not the sender, not another person)
    for (asker, n) in [
        (&joe, "invitation-mine:1"),
        (&fx.me, "invitation-mine:0"),
        (&ann, "invitation-mine:0"),
    ] {
        let mine = invoke(&fx.core, asker, "invitation.mine", "", &[])
            .await
            .unwrap();
        assert_eq!(mine.text, n);
    }
    let rows = rows_of(&fx.core, &joe, "invitations-mine").await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows_of(&fx.core, &ann, "invitations-mine")
            .await
            .unwrap()
            .len(),
        0
    );
}

#[tokio::test]
async fn the_invited_person_accepts_with_the_revision_she_saw_and_joins_in_one_step() {
    let fx = Fx::new().await;
    let group = fx.make("Team", Visibility::Everyone).await;
    let (joe, ann) = (fx.people.human("Joe Invited"), fx.people.human("Ann Other"));
    let sent = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[
            ("group", &record_id(group.id)),
            ("address", &mail("Joe Invited")),
        ],
    )
    .await
    .unwrap();
    let args = [("invitation", sent.record.as_str()), ("answer", "accept")];
    let seen = text(
        &rows_of(&fx.core, &joe, "invitations-mine").await.unwrap()[0],
        "revision",
    )
    .unwrap()
    .to_owned();
    assert_eq!(
        invoke_expect(&fx.core, &joe, "invitation.answer", &args, Some("999"))
            .await
            .unwrap_err()
            .kind()
            .key(),
        "conflict"
    );
    assert!(
        invoke_expect(&fx.core, &ann, "invitation.answer", &args, Some(&seen))
            .await
            .is_err(),
        "another person cannot answer for her"
    );
    let done = invoke_expect(&fx.core, &joe, "invitation.answer", &args, Some(&seen))
        .await
        .unwrap();
    assert_eq!(done.text, "invitation-accepted");
    let members = invoke(
        &fx.core,
        &fx.me,
        "group.member.list",
        "",
        &[("group", &record_id(group.id))],
    )
    .await
    .unwrap();
    assert_eq!(members.text, "member-list:2", "she is a member now");
    let mine = invoke(&fx.core, &joe, "invitation.mine", "", &[])
        .await
        .unwrap();
    assert_eq!(
        mine.text, "invitation-mine:0",
        "an answered invitation is not open"
    );
}

#[tokio::test]
async fn a_decline_and_a_revoke_close_the_invitation() {
    let fx = Fx::new().await;
    let group = fx.make("Team", Visibility::Everyone).await;
    let (joe, _ann) = (fx.people.human("Joe Invited"), fx.people.human("Ann Other"));
    let g = record_id(group.id);
    let one = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[("group", &g), ("address", &mail("Joe Invited"))],
    )
    .await
    .unwrap();
    let two = invoke(
        &fx.core,
        &fx.me,
        "invitation.send",
        "",
        &[("group", &g), ("address", &mail("Ann Other"))],
    )
    .await
    .unwrap();
    let rev = |rows: &[fs_kernel_interfaces::module::RecordView], id: &str| {
        let row = rows.iter().find(|r| r.id == id).unwrap();
        text(row, "revision").unwrap().to_owned()
    };
    let scope = format!("invitations?group={g}");
    let rows = rows_of(&fx.core, &fx.me, &scope).await.unwrap();
    let declined = invoke_expect(
        &fx.core,
        &joe,
        "invitation.answer",
        &[("invitation", &one.record), ("answer", "decline")],
        Some(&rev(&rows, &one.record)),
    )
    .await
    .unwrap();
    assert_eq!(declined.text, "invitation-declined");
    let args = [("invitation", two.record.as_str())];
    assert_eq!(
        invoke_expect(&fx.core, &fx.me, "invitation.revoke", &args, Some("999"))
            .await
            .unwrap_err()
            .kind()
            .key(),
        "conflict"
    );
    let revoked = invoke_expect(
        &fx.core,
        &fx.me,
        "invitation.revoke",
        &args,
        Some(&rev(&rows, &two.record)),
    )
    .await
    .unwrap();
    assert_eq!(revoked.text, "invitation-revoked");
    let rows = rows_of(&fx.core, &fx.me, &scope).await.unwrap();
    let state = |id: &str| {
        text(rows.iter().find(|r| r.id == id).unwrap(), "state")
            .unwrap()
            .to_owned()
    };
    assert_eq!(state(&one.record), "declined");
    assert_eq!(state(&two.record), "revoked");
}
