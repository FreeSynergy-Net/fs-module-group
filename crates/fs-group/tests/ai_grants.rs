//! Grants and an asker that is not known as a human (kills the hand mutants M3 and M9 of the review of 0.3.0).
//!
//! M3: `ai_rules` treated a holder of unknown agent status like a human. M9: `Asker::need_write` let a non-human asker write when
//! she held the right. The code was right; these tests hold it.
//!
//! Pattern: Scenario tests (given a person the facts port does not name a human, when a right is given to her or she uses one, then
//! the answer is a refusal; the human next to her is the control that the case is otherwise allowed).

mod common;

use common::{Fx, draft};
use fs_group_directory::groups::{Error, GroupInvitations, GroupRecords, GroupRights, Right};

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
    let unknown = fx.people.unknown("Una Unknown");
    let human = fx.people.human("Hal Helper");
    let guest = fx.people.human("Gus Guest");
    let other = fx.people.human("Olga Other");
    // A right that is not Manage at a plain group is accepted for either (the row is only refused for Manage / sensitive).
    for who in [&unknown, &human] {
        for right in [Right::AddMembers, Right::RemoveMembers] {
            fx.groups.grant(g.id, who, right).await.unwrap();
        }
    }
    // The control: the human holding the rights invites, and may revoke the invitation of somebody else.
    let h = fx.groups.as_actor(human);
    let kept = h.invite(g.id, &guest, None, None).await.unwrap();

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
