//! The ONE pending list of the conformance rules `LocalGroups` does not run yet, with a reason per entry.
//!
//! Pattern: Conformance suite (the contract's rules run against `LocalGroups`) + Ratchet (the list is compared for exact
//! equality with what the runners report as skipped, so it can only get shorter: whoever makes a rule run deletes its
//! line here, and a rule that starts or stops being skipped without a change of this list is red).
//!
//! The contract 0.6.1 has no "expected red" marker: a part the fixture does not offer makes its rules SKIPPED, never
//! passed, and the skip message names the missing parts. `LocalGroups` carries `GroupRecords` and `GroupMemberships`
//! only, so the fixture (`common/fixture.rs`) stays as it is until N-2/N-4 give it `nestings()` / `invitations()`.

mod common;

use common::Fx;
use common::fixture::Local;
use fs_group_directory::conformance::{
    run_conformance, run_group_invitations, run_group_log, run_group_nestings, run_group_rights,
};

/// Which runner reports the rule: the rule runs under the entry of the LAST trait it needs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Nestings,
    Invitations,
    Rights,
    Log,
}

/// One pending rule: the runner that reports it, the skip message the contract gives, the reason and who removes it.
struct Pending {
    entry: Entry,
    skip: &'static str,
    reason: &'static str,
}

const NEST: &str =
    "GroupNestings is not carried: edge + request tables, N-2 of CUT-group-nesting-invitations.md";
const INV: &str = "GroupInvitations is not carried: invitation table + pending-request base, N-4 of CUT-group-nesting-invitations.md";
const RIGHTS: &str =
    "GroupRights and GroupLog are not carried: not part of N-2/N-4, own later step of the module";

/// In the order `run_conformance` lists the rules. Only ever delete a line here, when its rule runs.
const PENDING: [Pending; 11] = [
    Pending {
        entry: Entry::Log,
        skip: "groups: needs GroupNestings + GroupRights + GroupLog",
        reason: RIGHTS,
    },
    Pending {
        entry: Entry::Rights,
        skip: "nesting: needs GroupNestings + GroupRights",
        reason: NEST,
    },
    Pending {
        entry: Entry::Nestings,
        skip: "deep: needs GroupNestings",
        reason: NEST,
    },
    Pending {
        entry: Entry::Rights,
        skip: "directions: needs GroupNestings + GroupRights",
        reason: NEST,
    },
    Pending {
        entry: Entry::Nestings,
        skip: "requests: needs GroupNestings",
        reason: NEST,
    },
    Pending {
        entry: Entry::Invitations,
        skip: "invitations: needs GroupInvitations",
        reason: INV,
    },
    Pending {
        entry: Entry::Rights,
        skip: "leaving: needs GroupNestings + GroupRights",
        reason: NEST,
    },
    Pending {
        entry: Entry::Log,
        skip: "rights: needs GroupRights + GroupLog",
        reason: RIGHTS,
    },
    Pending {
        entry: Entry::Log,
        skip: "hidden: needs GroupNestings + GroupInvitations + GroupRights + GroupLog",
        reason: "needs N-2, N-4 and the rights/log step together",
    },
    Pending {
        entry: Entry::Nestings,
        skip: "mirror: needs GroupNestings",
        reason: NEST,
    },
    Pending {
        entry: Entry::Nestings,
        skip: "single cycle: needs GroupNestings",
        reason: NEST,
    },
];

fn expected(entry: Option<Entry>) -> Vec<String> {
    PENDING
        .iter()
        .filter(|p| entry.is_none_or(|e| p.entry == e))
        .map(|p| p.skip.to_owned())
        .collect()
}

#[test]
fn every_pending_rule_names_its_reason() {
    assert!(
        PENDING.iter().all(|p| !p.reason.is_empty()),
        "a pending rule without a reason"
    );
}

#[tokio::test]
async fn the_whole_run_skips_exactly_the_pending_list() {
    let report = run_conformance(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert!(report.unverifiable.is_empty(), "{:#?}", report.unverifiable);
    assert_eq!(
        report.skipped,
        expected(None),
        "the pending list and the skipped rules differ"
    );
    assert!(!report.is_complete());
}

#[tokio::test]
async fn nestings_entry_skips_exactly_its_pending_rules_and_checks_nothing() {
    let report = run_group_nestings(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.skipped, expected(Some(Entry::Nestings)));
    assert_eq!(report.checked, 0, "nothing of a missing trait is checked");
}

#[tokio::test]
async fn invitations_entry_skips_exactly_its_pending_rules_and_checks_nothing() {
    let report = run_group_invitations(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.skipped, expected(Some(Entry::Invitations)));
    assert_eq!(report.checked, 0);
}

#[tokio::test]
async fn rights_entry_skips_exactly_its_pending_rules() {
    let report = run_group_rights(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.skipped, expected(Some(Entry::Rights)));
}

#[tokio::test]
async fn log_entry_skips_exactly_its_pending_rules() {
    let report = run_group_log(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.skipped, expected(Some(Entry::Log)));
}
