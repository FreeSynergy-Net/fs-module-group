//! The last way to manage a group (kills the hand mutant M7 of the review of 0.3.0: `last_way_to_manage` always false).
//!
//! The state is not reachable through the public calls (an owner can never leave, so a living group always has a manager by
//! membership); this is the defence in depth for rows that are there for another reason (a damaged store, a later way to end an
//! owner), so the test ends the owner row inside the crate and then asks the public `revoke_grant` as the holder of the grant.
//!
//! Pattern: Scenario test (given a group whose only way to manage is one `Manage` grant, when that grant is revoked, then `LastManager`).

use fs_kernel_group_directory::groups::{Error, GroupRecords, GroupRights, Right};

use crate::codec::id_value;
use crate::test_fx::{Fx, draft};

#[tokio::test]
async fn the_last_manage_grant_of_a_group_without_managers_cannot_be_revoked() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let keeper = fx.people.human("Kim Keeper");
    let grant = fx.groups.grant(g.id, &keeper, Right::Manage).await.unwrap();
    // No owner or manager membership is left (the one owner row ends); only the grant gives `Manage`.
    let c = fx.groups.store().begin().await.unwrap();
    let r = c
        .exec(
            "UPDATE group_membership SET until = since + 1 WHERE grp = ? AND until IS NULL",
            vec![id_value(g.id)],
        )
        .await;
    let r = c.finish(r).await.unwrap();
    assert_eq!(r, 1, "the one owner row ended");

    let k = fx.groups.as_actor(keeper);
    let revoked = k.revoke_grant(grant.id, grant.revision).await;
    assert!(matches!(revoked, Err(Error::LastManager)), "{revoked:?}");
    assert_eq!(
        k.grants(g.id).await.unwrap().len(),
        1,
        "the grant is still in force"
    );
}
