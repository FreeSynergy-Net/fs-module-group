//! The conformance rules of `GroupRecords` (`run_group_records` of the contract) against `LocalGroups`: green and
//! with nothing skipped for this part. `LocalGroups` carries only `GroupRecords` here, so every other entry is skipped.

mod common;

use std::sync::atomic::Ordering;

use async_trait::async_trait;
use common::Fx;
use fs_group_directory::conformance::{ConformanceFixture, run_group_nestings, run_group_records};
use fs_group_directory::groups::GroupRecords;
use fs_group_directory::groups::shared::PersonRef;

struct Local(Fx);

#[async_trait]
impl ConformanceFixture for Local {
    fn records(&self) -> Option<&dyn GroupRecords> {
        Some(&self.0.groups)
    }
    async fn me(&self) -> Option<PersonRef> {
        Some(self.0.me.clone())
    }
    // The asker of a `LocalGroups` is fixed at open; only "me" is offered.
    async fn act_as(&self, who: &PersonRef) -> bool {
        *who == self.0.me
    }
    async fn advance_clock(&self, millis: i64) -> bool {
        self.0.now.fetch_add(millis, Ordering::SeqCst);
        true
    }
}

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
