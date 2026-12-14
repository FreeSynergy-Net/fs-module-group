//! The conformance rules of `GroupRecords` (`run_group_records` of the contract) against `LocalGroups`: green and
//! with nothing skipped for this part. `LocalGroups` also carries `GroupMemberships` (tested in `conformance_members`); the skipped rules of the other traits are pinned in `conformance_pending`.
//!
//! Pattern: Conformance suite (the rules of the contract for `GroupRecords` run against the one provider `LocalGroups`).

mod common;

use common::Fx;
use common::fixture::Local;

use fs_kernel_group_directory::conformance::run_group_records;

#[tokio::test]
async fn local_groups_pass_the_records_rules_without_a_skip() {
    let fx = Local(Fx::new().await);
    let report = run_group_records(&fx).await;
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
        report.checked() >= 10,
        "only {} checks ran",
        report.checked()
    );
}
