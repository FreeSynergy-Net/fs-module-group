//! The rules of 0.3.3: who may hold a right (one rule at grant time and at use), a `Manage` grant to a group needs a human member, and an
//! accept never changes the role of a member that already is one.
//!
//! Pattern: Scenario tests (given a standing at grant time, when it turns or the right is used, then the answer is a typed refusal and
//! nothing is written; the human next to it is the control).

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::group_ref;
use fs_kernel_group_directory::groups::{
    Error, GroupInvitations, GroupMemberships, GroupRecords, GroupRights, InvitationAnswer,
    MemberFilter, Right, role_manager,
};

#[tokio::test]
async fn an_ai_or_unknown_person_is_given_no_add_remove_or_manage_right_at_grant_time() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let cases = [
        (fx.people.agent("Bot"), Error::AgentNotAdmin),
        (fx.people.unknown("Una Unknown"), Error::AiStatusUnknown),
    ];
    for (who, want) in cases {
        for right in [Right::AddMembers, Right::RemoveMembers, Right::Manage] {
            let r = fx.groups.grant(g.id, &who, right).await;
            assert_eq!(r.expect_err("refused"), want, "{right:?}");
        }
        // Reading a plain group is still open to them.
        fx.groups.grant(g.id, &who, Right::Read).await.unwrap();
    }
    // Only the two Read grants stand; the human is the control.
    assert_eq!(fx.groups.grants(g.id).await.unwrap().len(), 2);
    let hal = fx.people.human("Hal Human");
    for right in [Right::AddMembers, Right::RemoveMembers, Right::Manage] {
        fx.groups.grant(g.id, &hal, right).await.unwrap();
    }
}

#[tokio::test]
async fn a_right_given_to_a_human_does_not_work_once_she_is_named_an_ai_or_unknown() {
    for status in [Some(true), None] {
        let fx = Fx::new().await;
        let g = fx.groups.create(draft("Chor")).await.unwrap();
        let hal = fx.people.human("Hal Helper");
        let gus = fx.people.human("Gus Guest");
        for right in [Right::AddMembers, Right::RemoveMembers] {
            fx.groups.grant(g.id, &hal, right).await.unwrap();
        }
        let h = fx.groups.as_actor(hal.clone());
        // The control: as a human the grant works.
        let m = h.add_member(g.id, &gus, None).await.unwrap();
        assert!(
            h.my_rights(g.id)
                .await
                .unwrap()
                .contains(&Right::AddMembers)
        );
        // At use: the same rule as at grant time refuses (the right is still on file).
        assert!(fx.people.mark(&hal, status));
        let r = h.remove_member(m.id, m.revision).await;
        assert!(
            matches!(r, Err(Error::Forbidden { .. })),
            "{status:?}: {r:?}"
        );
        let r = h.add_member(g.id, &fx.people.human("Ida"), None).await;
        assert!(
            matches!(r, Err(Error::Forbidden { .. })),
            "{status:?}: {r:?}"
        );
        assert_eq!(fx.groups.grants(g.id).await.unwrap().len(), 2);
    }
}

#[tokio::test]
async fn a_manage_grant_to_a_group_without_a_human_member_is_refused() {
    let fx = Fx::new().await;
    let target = fx.groups.create(draft("Chor")).await.unwrap();
    // The holder group is made by Olga (its owner) and has Gus; both are named unknown afterwards: no human among its members.
    let olga = fx.people.human("Olga Owner");
    let holder = fx
        .groups
        .as_actor(olga.clone())
        .create(draft("Helfer"))
        .await
        .unwrap();
    let as_olga = fx.groups.as_actor(olga.clone());
    let gus = fx.people.human("Gus Guest");
    as_olga.add_member(holder.id, &gus, None).await.unwrap();
    assert!(fx.people.mark(&gus, None));
    assert!(fx.people.mark(&olga, Some(true)));
    let r = fx
        .groups
        .grant(target.id, &group_ref(holder.id), Right::Manage)
        .await;
    assert!(matches!(r, Err(Error::AgentNotAdmin)), "{r:?}");
    // Other rights to the same group are not affected by the rule.
    fx.groups
        .grant(target.id, &group_ref(holder.id), Right::AddMembers)
        .await
        .unwrap();
    // The control: a human among the members makes the same grant work.
    assert!(fx.people.mark(&olga, Some(false)));
    fx.groups
        .grant(target.id, &group_ref(holder.id), Right::Manage)
        .await
        .unwrap();
}

#[tokio::test]
async fn accepting_with_another_role_than_the_membership_held_changes_nothing() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let gus = fx.people.human("Gus Guest");
    let held = fx.groups.add_member(g.id, &gus, None).await.unwrap();
    let role = role_manager();
    let inv = fx
        .groups
        .invite(g.id, &gus, Some(&role), None)
        .await
        .unwrap();
    let by = fx.groups.as_actor(gus.clone());
    let r = by
        .answer_invitation(inv.id, inv.revision, InvitationAnswer::Accept)
        .await;
    assert!(
        matches!(r, Err(Error::AlreadyThere(id)) if id == held.id),
        "{r:?}"
    );
    // The invitation is as it was (still open), the membership keeps its role, and no second membership appeared.
    let stored = fx.groups.invitations(g.id).await.unwrap();
    assert_eq!(stored[0].revision, inv.revision);
    let mine: Vec<_> = fx
        .groups
        .members(g.id, MemberFilter::Current, None, 20)
        .await
        .unwrap()
        .items
        .into_iter()
        .filter(|m| m.person == gus)
        .collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].role, None);
    // The same role stays the idempotent `Joined`.
    let same = fx.groups.invite(g.id, &gus, None, None).await;
    assert!(matches!(same, Err(Error::AlreadyThere(_))), "{same:?}");
}
