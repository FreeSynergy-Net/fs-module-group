//! The conformance rules of `GroupMemberships` (`run_group_memberships` of the contract) against `LocalGroups`: green,
//! and with nothing skipped for this part. Rules that need nesting, invitations, rights or the log belong to the entries
//! of those traits and are pinned as skipped in `conformance_pending`.
//!
//! Pattern: Conformance suite (the rules of the contract for `GroupMemberships` run against the one provider `LocalGroups`).

mod common;

use common::Fx;
use common::fixture::Local;
use fs_kernel_group_directory::conformance::run_group_memberships;

#[tokio::test]
async fn local_groups_pass_the_members_rules_without_a_skip() {
    let fx = Local(Fx::new().await);
    let report = run_group_memberships(&fx).await;
    assert!(
        report.failures().is_empty(),
        "failed: {:#?}",
        report.failures()
    );
    assert!(
        report.skipped().is_empty(),
        "skipped: {:#?}",
        report.skipped()
    );
    assert!(
        report.unverifiable().is_empty(),
        "{:#?}",
        report.unverifiable()
    );
    assert!(
        report.checked() >= 20,
        "only {} checks ran",
        report.checked()
    );
}
