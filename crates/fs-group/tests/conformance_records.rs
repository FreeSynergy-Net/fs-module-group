//! The conformance rules of `GroupRecords` (`run_group_records` of the contract) against `LocalGroups`: green and
//! with nothing skipped for this part. `LocalGroups` also carries `GroupMemberships` (tested in `conformance_members`); the entries of the other traits are skipped.
//!
//! Pattern: Conformance suite (the rules of the contract for `GroupRecords` run against the one provider `LocalGroups`).

mod common;

use common::Fx;
use common::fixture::Local;

use fs_group_directory::conformance::{run_group_nestings, run_group_records};

#[tokio::test]
async fn local_groups_pass_the_records_rules_without_a_skip() {
    let fx = Local(Fx::new().await);
    let report = run_group_records(&fx).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert!(report.skipped.is_empty(), "skipped: {:#?}", report.skipped);
    assert!(report.unverifiable.is_empty(), "{:#?}", report.unverifiable);
    assert!(report.checked >= 10, "only {} checks ran", report.checked);
}

#[tokio::test]
async fn the_traits_it_does_not_carry_are_skipped_not_passed() {
    let fx = Local(Fx::new().await);
    let report = run_group_nestings(&fx).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.checked, 0, "nothing of a missing trait is checked");
    assert!(!report.is_complete());
}
