//! Invitations beyond the conformance rules: the profile lifetime, the AI rules, the one transaction of accepting, the trash.
//!
//! Pattern: Test fixture cases (same provider and store, one handle per asking person via `as_actor`).

mod common;

use std::time::Duration;

use common::{Fx, START, draft};
use fs_group::{Clock, LocalGroups};
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::Utc;
use fs_kernel_group_directory::groups::{
    Error, GroupInvitations, GroupLog, GroupMemberships, GroupRecords, HistoryKind,
    InvitationAnswer, InvitationOutcome, InvitationState, MemberFilter,
};
use std::sync::Arc;
use std::sync::atomic::AtomicI64;

#[tokio::test]
async fn an_invitation_without_an_end_follows_the_lifetime_of_the_profile() {
    let now = Arc::new(AtomicI64::new(START));
    let people = Arc::new(FakePeople::new());
    let me = people.human("Mia Owner");
    let groups = LocalGroups::open(
        ":memory:",
        me,
        Clock::from_counter(now.clone()),
        people.clone(),
        people.clone(),
    )
    .await
    .unwrap()
    .with_people(people.clone())
    .with_invitation_lifetime(Duration::from_secs(3600));
    let g = groups.create(draft("Chor")).await.unwrap();
    let guest = people.human("Gus Guest");
    let inv = groups.invite(g.id, &guest, None, None).await.unwrap();
    assert_eq!(inv.expires, Some(Utc::from_millis(START + 3_600_000)));
}

#[tokio::test]
async fn without_a_profile_lifetime_an_invitation_does_not_run_out() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let guest = fx.people.human("Gus Guest");
    let inv = fx.groups.invite(g.id, &guest, None, None).await.unwrap();
    assert_eq!(inv.expires, None);
    fx.advance(10 * 365 * 24 * 3_600_000);
    let seen = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(seen[0].state, InvitationState::Pending);
}

#[tokio::test]
async fn an_answer_too_late_stores_the_expiry_with_its_log_entry_and_still_says_expired() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let guest = fx.people.human("Gus Guest");
    let end = Utc::from_millis(START + 1000);
    let inv = fx
        .groups
        .invite(g.id, &guest, None, Some(end))
        .await
        .unwrap();
    fx.advance(2000);
    let me = fx.groups.as_actor(guest.clone());
    let r = me
        .answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
        .await;
    assert!(matches!(r, Err(Error::Expired { at }) if at == end));
    assert_eq!(me.my_invitations().await.unwrap().len(), 0);
    // the failed answer was committed: the state is stored and the log says so
    let stored = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(stored[0].state, InvitationState::Expired);
    assert!(stored[0].answered.is_some());
    let log = fx.groups.history(g.id, None, 20).await.unwrap().items;
    assert!(matches!(
        log.last().unwrap().kind,
        HistoryKind::InvitationClosed {
            state: InvitationState::Expired,
            ..
        }
    ));
    let again = me
        .answer_invitation(inv.id, stored[0].revision, InvitationAnswer::Accept)
        .await;
    assert!(matches!(
        again,
        Err(Error::InvitationClosed(InvitationState::Expired))
    ));
    let members = fx
        .groups
        .members(g.id, MemberFilter::Current, None, 10)
        .await
        .unwrap();
    assert_eq!(members.items.len(), 1);
    // a new invitation is possible: the expired one is no open one
    fx.groups.invite(g.id, &guest, None, None).await.unwrap();
}

#[tokio::test]
async fn an_asking_ai_neither_invites_nor_sees_a_sensitive_invitation() {
    let fx = Fx::new().await;
    let mut d = draft("Hush");
    d.sensitive = true;
    let g = fx.groups.create(d).await.unwrap();
    let guest = fx.people.human("Gus Guest");
    let inv = fx.groups.invite(g.id, &guest, None, None).await.unwrap();
    let plain = fx.groups.create(draft("Chor")).await.unwrap();
    let bot = fx.groups.as_actor(fx.people.agent("Bot"));
    assert!(matches!(
        bot.invitations(g.id).await,
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        bot.revoke_invitation(inv.id, inv.revision).await,
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        bot.answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
            .await,
        Err(Error::NotFound(_))
    ));
    // on a plain group an AI is refused for want of a right, and an AI invitee is refused
    assert!(matches!(
        bot.invite(plain.id, &guest, None, None).await,
        Err(Error::Forbidden { .. })
    ));
    let other = fx.people.agent("Other Bot");
    assert!(matches!(
        fx.groups.invite(plain.id, &other, None, None).await,
        Err(Error::AiNotMember { .. })
    ));
}

#[tokio::test]
async fn accepting_is_one_step_and_the_membership_names_its_invitation() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let guest = fx.people.human("Gus Guest");
    let inv = fx.groups.invite(g.id, &guest, None, None).await.unwrap();
    let me = fx.groups.as_actor(guest.clone());
    // somebody else cannot answer for her
    let stranger = fx.groups.as_actor(fx.people.human("Sam Stranger"));
    assert!(matches!(
        stranger
            .answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
            .await,
        Err(Error::NotInvitee)
    ));
    let Ok(InvitationOutcome::Joined(m)) = me
        .answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
        .await
    else {
        panic!("accepting must join");
    };
    assert_eq!(m.from_invitation, Some(inv.id));
    assert_eq!(m.added_by, fx.me);
    let all = fx
        .groups
        .members(g.id, MemberFilter::Current, None, 10)
        .await
        .unwrap();
    assert_eq!(all.items.len(), 2);
    // the invitation is closed for everybody, and the group's list says so
    let list = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(list[0].state, InvitationState::Accepted);
    assert!(matches!(
        fx.groups.revoke_invitation(inv.id, list[0].revision).await,
        Err(Error::InvitationClosed(InvitationState::Accepted))
    ));
    // every write left its entry: the invitation, the new member, the answer (by the invited person)
    let log = fx.groups.history(g.id, None, 20).await.unwrap().items;
    let tail: Vec<_> = log.iter().rev().take(3).collect();
    assert!(matches!(tail[0].kind, HistoryKind::InvitationClosed { .. }));
    assert_eq!(tail[0].actor, guest);
    assert!(matches!(tail[1].kind, HistoryKind::MemberAdded { .. }));
    assert!(matches!(tail[2].kind, HistoryKind::Invited { .. }));
}

#[tokio::test]
async fn the_invitations_of_a_trashed_group_are_hidden_until_it_is_restored() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let guest = fx.people.human("Gus Guest");
    let inv = fx.groups.invite(g.id, &guest, None, None).await.unwrap();
    let me = fx.groups.as_actor(guest.clone());
    let gone = fx.groups.delete(g.id, g.revision).await.unwrap();
    assert_eq!(me.my_invitations().await.unwrap().len(), 0);
    assert!(matches!(
        me.answer_invitation(inv.id, inv.revision, InvitationAnswer::Decline)
            .await,
        Err(Error::NotFound(_))
    ));
    assert_eq!(gone.id, g.id);
    fx.groups.restore(g.id).await.unwrap();
    assert_eq!(me.my_invitations().await.unwrap().len(), 1);
}

#[tokio::test]
async fn giving_the_manager_role_needs_manage_for_a_direct_add_as_for_an_invitation() {
    use fs_kernel_group_directory::groups::{GroupRights, Right, role_manager};
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let helper = fx.people.human("Hal Helper");
    fx.groups
        .grant(g.id, &helper, Right::AddMembers)
        .await
        .unwrap();
    let guest = fx.people.human("Gus Guest");
    let h = fx.groups.as_actor(helper);
    let role = role_manager();
    for r in [
        h.add_member(g.id, &guest, Some(&role)).await.map(|_| ()),
        h.invite(g.id, &guest, Some(&role), None).await.map(|_| ()),
    ] {
        assert!(matches!(
            r,
            Err(Error::Forbidden {
                right: Right::Manage,
                ..
            })
        ));
    }
    h.add_member(g.id, &guest, None).await.unwrap();
}
