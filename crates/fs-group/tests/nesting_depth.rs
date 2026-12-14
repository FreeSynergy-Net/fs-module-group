//! The depth limit of nesting is data the provider is given (the profile value): the contract rules run with the contract's
//! ceiling, a lowered limit is the module's own wiring and no contract rule runs it.
//!
//! Pattern: Test fixture case (one provider, a handle with a lowered limit). This is what stays of the stand-in cases of N-2; the
//! contract's rules `nesting`, `directions`, `leaving`, `deep`, `requests` now judge the rest.

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_group_directory::groups::{
    Error, GroupNestings, GroupRecords, NestOutcome, NestingMode,
};

async fn linked(
    groups: &fs_group::LocalGroups,
    child: ObjectId,
    parent: ObjectId,
    mode: NestingMode,
) -> fs_kernel_group_directory::groups::Nesting {
    match groups.request_nesting(child, parent, mode).await.unwrap() {
        NestOutcome::Linked(e) => e,
        NestOutcome::Requested(_) => panic!("a request, not an edge"),
    }
}

#[tokio::test]
async fn the_depth_limit_is_data_the_provider_is_given() {
    let fx = Fx::new().await;
    let groups = fx.groups.as_actor(fx.me.clone()).with_depth_limit(2);
    let ids: Vec<ObjectId> = {
        let mut v = Vec::new();
        for i in 0..4 {
            v.push(groups.create(draft(&format!("d{i}"))).await.unwrap().id);
        }
        v
    };
    linked(&groups, ids[0], ids[1], NestingMode::BottomUp).await;
    linked(&groups, ids[1], ids[2], NestingMode::BottomUp).await;
    assert!(matches!(
        groups
            .request_nesting(ids[2], ids[3], NestingMode::BottomUp)
            .await,
        Err(Error::TooDeep { max: 2 })
    ));
}
