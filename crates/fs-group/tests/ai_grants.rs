//! Grants and an asker that is not known as a human (kills the hand mutants M3 and M9 of the review of 0.3.0).
//!
//! M3: `ai_rules` treated a holder of unknown agent status like a human. M9: `Asker::need_write` let a non-human asker write when
//! she held the right. The code was right; these tests hold it.
//!
//! Pattern: Scenario tests (given a person the facts port does not name a human, when a right is given to her or she uses one, then
//! the answer is a refusal; the human next to her is the control that the case is otherwise allowed).

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::{
    Error, GroupInvitations, GroupMemberships, GroupRecords, GroupRights, Right, role_manager,
};

#[tokio::test]
async fn a_person_of_unknown_status_gets_no_manage_grant_and_no_grant_at_a_sensitive_group() {
    let fx = Fx::new().await;
    let plain = fx.groups.create(draft("Chor")).await.unwrap();
    let mut d = draft("Vorstand");
    d.sensitive = true;
    let sensitive = fx.groups.create(d).await.unwrap();
    let unknown = fx.people.unknown("Una Unknown");
    let human = fx.people.human("Hal Human");

    // Manage: refused for a holder of unknown status, whatever the group.
    let r = fx.groups.grant(plain.id, &unknown, Right::Manage).await;
    assert!(matches!(r, Err(Error::AiStatusUnknown)), "{r:?}");
    // Any right at a sensitive group: refused too.
    for right in [Right::Read, Right::AddMembers, Right::Manage] {
        let r = fx.groups.grant(sensitive.id, &unknown, right).await;
        assert!(matches!(r, Err(Error::AiStatusUnknown)), "{right:?}: {r:?}");
    }
    // Nothing was written.
    assert_eq!(fx.groups.grants(plain.id).await.unwrap().len(), 0);
    assert_eq!(fx.groups.grants(sensitive.id).await.unwrap().len(), 0);

    // The control: a known human gets both.
    fx.groups
        .grant(plain.id, &human, Right::Manage)
        .await
        .unwrap();
    fx.groups
        .grant(sensitive.id, &human, Right::AddMembers)
        .await
        .unwrap();
}

#[tokio::test]
async fn an_asker_not_named_a_human_is_refused_to_invite_and_to_revoke_an_invitation_holding_the_right()
 {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    // Una is a human when the rights are given (an unknown person is refused them), then her status is lost.
    let unknown = fx.people.human("Una Unknown");
    let human = fx.people.human("Hal Helper");
    let guest = fx.people.human("Gus Guest");
    let other = fx.people.human("Olga Other");
    // The same rights are given to both (an AI or an unknown person gets them refused at grant time, see `k1_rules`).
    for who in [&unknown, &human] {
        for right in [Right::AddMembers, Right::RemoveMembers] {
            fx.groups.grant(g.id, who, right).await.unwrap();
        }
    }
    // The control: the human holding the rights invites, and may revoke the invitation of somebody else.
    let h = fx.groups.as_actor(human);
    let kept = h.invite(g.id, &guest, None, None).await.unwrap();

    assert!(fx.people.mark(&unknown, None));
    // Una holds the same rights and is refused: she cannot invite, and she cannot revoke an invitation of another person.
    let u = fx.groups.as_actor(unknown);
    let invite = u.invite(g.id, &other, None, None).await;
    assert!(
        matches!(
            invite,
            Err(Error::Forbidden {
                right: Right::AddMembers,
                ..
            })
        ),
        "{invite:?}"
    );
    let revoked = u.revoke_invitation(kept.id, kept.revision).await;
    assert!(
        matches!(
            revoked,
            Err(Error::Forbidden {
                right: Right::RemoveMembers,
                ..
            })
        ),
        "{revoked:?}"
    );
    // The human can revoke it (the same call, the same rights).
    h.revoke_invitation(kept.id, kept.revision).await.unwrap();
}

/// The direct writes of members (add, set role, remove) need an asker the facts port names a human, even for a manager (K4).
#[tokio::test]
async fn a_manager_the_facts_port_no_longer_names_a_human_is_refused_every_direct_member_write() {
    for status in [None, Some(true)] {
        let fx = Fx::new().await;
        let g = fx.groups.create(draft("Chor")).await.unwrap();
        let hal = fx.people.human("Hal Manager");
        let gus = fx.people.human("Gus Guest");
        let olga = fx.people.human("Olga Other");
        let manager = role_manager();
        fx.groups
            .add_member(g.id, &hal, Some(&manager))
            .await
            .unwrap();
        let target = fx.groups.add_member(g.id, &gus, None).await.unwrap();
        // The control: as a human she manages (adds, changes a role, removes).
        let h = fx.groups.as_actor(hal.clone());
        let mine = h.add_member(g.id, &olga, None).await.unwrap();
        h.set_role(mine.id, mine.revision, Some(&manager))
            .await
            .unwrap();
        // The status turns: unknown, or an agent. The rights she holds do not change; her standing as an asker does.
        assert!(fx.people.mark(&hal, status));
        let cases = [
            (
                "add",
                h.add_member(g.id, &fx.people.human("Ida New"), None)
                    .await
                    .map(|_| ()),
            ),
            (
                "set_role",
                h.set_role(target.id, target.revision, Some(&manager))
                    .await
                    .map(|_| ()),
            ),
            ("remove", h.remove_member(target.id, target.revision).await),
        ];
        for (what, r) in cases {
            assert!(
                matches!(r, Err(Error::Forbidden { .. })),
                "{what} by an asker with status {status:?}: {r:?}"
            );
        }
        // Nothing changed: Gus is still a member, without role.
        let current = fx
            .groups
            .members(
                g.id,
                fs_kernel_group_directory::groups::MemberFilter::Current,
                None,
                20,
            )
            .await
            .unwrap();
        assert!(
            current
                .items
                .iter()
                .any(|m| m.id == target.id && m.role.is_none())
        );
    }
}
