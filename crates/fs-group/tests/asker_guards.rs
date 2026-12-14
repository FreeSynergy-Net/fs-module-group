//! The guards of 0.3.2: `create`, `update`, `delete` and `restore` ask the asker-is-human rule (`Asker::need_write`), and the answer to an
//! invitation or a nesting request asks again whether the SENDER still is a human who holds the right the sending needed.
//!
//! Pattern: Scenario tests (given a person who held the right or was a human at sending time, when her right is taken away or her status
//! turns unknown or AI, then the answer is a refusal and nothing is written; the untouched case beside it is the control).

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{
    Error, GroupInvitations, GroupLog, GroupMemberships, GroupNestings, GroupPatch, GroupQuery,
    GroupRecords, GroupRights, HistoryKind, InvitationAnswer, InvitationOutcome, InvitationState,
    MemberFilter, NestOutcome, NestingMode, ParentFilter, RequestAnswer, RequestSide, RequestState,
    Right, role_manager,
};

async fn joined(
    fx: &Fx,
    group: fs_kernel_group_directory::groups::shared::ObjectId,
    who: &PersonRef,
) -> bool {
    let page = fx
        .groups
        .members(group, MemberFilter::Current, None, 50)
        .await
        .unwrap();
    page.items.iter().any(|m| m.person == *who)
}

fn forbidden<T: std::fmt::Debug>(r: Result<T, Error>, wanted: Right) {
    let e = r.expect_err("refused");
    assert!(
        matches!(e, Error::Forbidden { right, .. } if right == wanted),
        "{e:?}"
    );
}

#[tokio::test]
async fn a_person_not_named_a_human_cannot_create_a_group() {
    let fx = Fx::new().await;
    for who in [fx.people.unknown("Una Unknown"), fx.people.agent("Bot")] {
        let r = fx.groups.as_actor(who).create(draft("Chor")).await;
        forbidden(r, Right::Manage);
    }
    // Nothing was made: no group, so no owner-member either.
    let all = fx
        .groups
        .list(
            &GroupQuery {
                text: String::new(),
                parent: ParentFilter::Any,
                member: None,
                include_deleted: true,
            },
            None,
            50,
        )
        .await
        .unwrap()
        .items;
    assert_eq!(all.len(), 0, "{all:?}");
    // The control: a human creates.
    fx.groups.create(draft("Chor")).await.unwrap();
}

#[tokio::test]
async fn a_creator_whose_status_got_lost_cannot_update_delete_or_restore() {
    let fx = Fx::new().await;
    let owner = fx.people.human("Olga Owner");
    let h = fx.groups.as_actor(owner.clone());
    let g = h.create(draft("Chor")).await.unwrap();
    let gone = h.create(draft("Weg")).await.unwrap();
    let deleted = h.delete(gone.id, gone.revision).await.unwrap();
    assert_eq!(deleted.id, gone.id);
    let rename = || GroupPatch {
        name: Some("Neu".to_owned()),
        ..GroupPatch::default()
    };
    for status in [None, Some(true)] {
        assert!(fx.people.mark(&owner, status));
        forbidden(h.update(g.id, g.revision, rename()).await, Right::Manage);
        forbidden(h.delete(g.id, g.revision).await, Right::Manage);
        forbidden(h.restore(gone.id).await, Right::Manage);
    }
    // Nothing moved.
    let now = fx.groups.get(g.id).await.unwrap().unwrap();
    assert_eq!((now.revision, now.name.as_str()), (g.revision, "Chor"));
    // The control: the same person as a human again does all three.
    assert!(fx.people.mark(&owner, Some(false)));
    h.update(g.id, g.revision, rename()).await.unwrap();
    h.restore(gone.id).await.unwrap();
}

/// `me` owns the group; `helper` holds `right` as a grant and invites `guest` (with `role`).
async fn invited(
    fx: &Fx,
    right: Right,
    role: Option<&fs_kernel_group_directory::groups::RoleRef>,
) -> (
    fs_kernel_group_directory::groups::Group,
    PersonRef,
    PersonRef,
    fs_kernel_group_directory::groups::Grant,
    fs_kernel_group_directory::groups::Invitation,
) {
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let helper = fx.people.human("Hal Helper");
    let guest = fx.people.human("Gus Guest");
    let grant = fx.groups.grant(g.id, &helper, right).await.unwrap();
    let inv = fx
        .groups
        .as_actor(helper.clone())
        .invite(g.id, &guest, role, None)
        .await
        .unwrap();
    (g, helper, guest, grant, inv)
}

#[tokio::test]
async fn an_invitation_of_a_demoted_inviter_cannot_be_accepted() {
    let fx = Fx::new().await;
    let (g, _, guest, grant, inv) = invited(&fx, Right::AddMembers, None).await;
    fx.groups
        .revoke_grant(grant.id, grant.revision)
        .await
        .unwrap();
    let by = fx.groups.as_actor(guest.clone());
    forbidden(
        by.answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
            .await,
        Right::AddMembers,
    );
    // No member; the invitation is closed as revoked (stored and logged), so it cannot be answered any more.
    assert!(!joined(&fx, g.id, &guest).await);
    let stored = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(stored[0].state, InvitationState::Revoked);
    let log = fx.groups.history(g.id, None, 20).await.unwrap().items;
    assert!(matches!(
        log.last().unwrap().kind,
        HistoryKind::InvitationClosed {
            state: InvitationState::Revoked,
            ..
        }
    ));
    let again = by
        .answer_invitation(inv.id, stored[0].revision, InvitationAnswer::Accept)
        .await;
    assert!(
        matches!(
            again,
            Err(Error::InvitationClosed(InvitationState::Revoked))
        ),
        "{again:?}"
    );
}

#[tokio::test]
async fn an_invitation_of_an_inviter_who_became_an_ai_or_unknown_cannot_be_accepted() {
    for status in [Some(true), None] {
        let fx = Fx::new().await;
        let (g, helper, guest, _, inv) = invited(&fx, Right::AddMembers, None).await;
        assert!(fx.people.mark(&helper, status));
        let by = fx.groups.as_actor(guest.clone());
        forbidden(
            by.answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
                .await,
            Right::AddMembers,
        );
        assert!(!joined(&fx, g.id, &guest).await);
        // The invitation is closed; the control: a human again invites afresh and that one is accepted.
        let stored = fx.groups.invitations(g.id).await.unwrap();
        assert_eq!(stored[0].state, InvitationState::Revoked);
        assert!(fx.people.mark(&helper, Some(false)));
        let fresh = fx
            .groups
            .as_actor(helper)
            .invite(g.id, &guest, None, None)
            .await
            .unwrap();
        let r = by
            .answer_invitation(fresh.id, fresh.revision, InvitationAnswer::Accept)
            .await;
        assert!(matches!(r, Ok(InvitationOutcome::Joined(_))), "{r:?}");
    }
}

#[tokio::test]
async fn a_manager_role_invitation_needs_manage_of_the_inviter_still_at_accept_time() {
    let fx = Fx::new().await;
    let role = role_manager();
    let (g, helper, guest, grant, inv) = invited(&fx, Right::Manage, Some(&role)).await;
    // She keeps adding members but loses Manage: the role she offered is no longer hers to give.
    fx.groups
        .revoke_grant(grant.id, grant.revision)
        .await
        .unwrap();
    fx.groups
        .grant(g.id, &helper, Right::AddMembers)
        .await
        .unwrap();
    let by = fx.groups.as_actor(guest.clone());
    forbidden(
        by.answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
            .await,
        Right::Manage,
    );
    assert!(!joined(&fx, g.id, &guest).await);
    let stored = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(stored[0].state, InvitationState::Revoked);
}

#[tokio::test]
async fn a_nesting_request_of_a_demoted_or_changed_requester_cannot_be_approved() {
    for how in ["demoted", "ai", "unknown"] {
        let fx = Fx::new().await;
        let parent = fx.groups.create(draft("parent")).await.unwrap();
        let child = fx.groups.create(draft("child")).await.unwrap();
        let other = fx.people.human("Other");
        let grant = fx
            .groups
            .grant(child.id, &other, Right::Manage)
            .await
            .unwrap();
        let theirs = fx.groups.as_actor(other.clone());
        let Ok(NestOutcome::Requested(r)) = theirs
            .request_nesting(child.id, parent.id, NestingMode::BottomUp)
            .await
        else {
            panic!("a request")
        };
        match how {
            "demoted" => fx
                .groups
                .revoke_grant(grant.id, grant.revision)
                .await
                .unwrap(),
            "ai" => assert!(fx.people.mark(&other, Some(true))),
            _ => assert!(fx.people.mark(&other, None)),
        }
        let refused = fx
            .groups
            .answer_nesting_request(r.id, r.revision, RequestAnswer::Approve)
            .await;
        assert!(
            matches!(refused, Err(Error::RequestClosed(RequestState::Withdrawn))),
            "{how}: {refused:?}"
        );
        // No edge; the request is closed as withdrawn (stored), so it cannot be answered any more.
        let edges = fx
            .groups
            .nestings(
                child.id,
                fs_kernel_group_directory::groups::NestingSide::AsChild,
            )
            .await
            .unwrap();
        assert_eq!(edges.len(), 0, "{edges:?}");
        let stored = fx
            .groups
            .nesting_requests(parent.id, RequestSide::Incoming)
            .await
            .unwrap();
        assert_eq!(stored.len(), 1, "{how}");
        assert_eq!(stored[0].state, RequestState::Withdrawn, "{how}");
    }
}

#[tokio::test]
async fn an_untouched_requester_is_approved() {
    let fx = Fx::new().await;
    let parent = fx.groups.create(draft("parent")).await.unwrap();
    let other = fx.people.human("Other");
    let theirs = fx.groups.as_actor(other);
    let child = theirs.create(draft("child")).await.unwrap();
    let Ok(NestOutcome::Requested(r)) = theirs
        .request_nesting(child.id, parent.id, NestingMode::BottomUp)
        .await
    else {
        panic!("a request")
    };
    fx.groups
        .answer_nesting_request(r.id, r.revision, RequestAnswer::Approve)
        .await
        .unwrap();
}
