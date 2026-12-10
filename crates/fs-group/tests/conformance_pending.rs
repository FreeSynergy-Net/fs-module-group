//! The ONE pending list of the conformance rules `LocalGroups` does not run yet, with a reason per entry.
//!
//! Pattern: Conformance suite (the contract's rules run against `LocalGroups`) + Ratchet (the list is compared for exact
//! equality with what the runners report as skipped, so it can only get shorter: whoever makes a rule run deletes its
//! line here, and a rule that starts or stops being skipped without a change of this list is red).
//!
//! The contract 0.6.1 has no "expected red" marker: a part the fixture does not offer makes its rules SKIPPED, never
//! passed, and the skip message names the missing parts. `LocalGroups` carries `GroupRecords`, `GroupMemberships`,
//! `GroupNestings` (N-2), `GroupRights` and `GroupLog` (N-2b/N-2c) and `GroupInvitations` (N-4).
//! The rules `groups`, `nesting`, `deep`, `directions`, `requests`, `leaving` and `rights` run now; the rule `invitations` runs through
//! its own entry (`run_group_invitations`, fixture `with_invitations`) and passes. The whole run withholds `GroupInvitations` from the
//! fixture, because the rule `hidden` needs every part and cannot pass yet (see `HIDDEN`); the nesting part of `mirror` and
//! `single cycle` runs and its mirror part waits for the mirror.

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

const MIRROR: &str = "the nesting part runs; its mirror part needs Mirroring and a directory: the Kanidm mirror step (KA-5/6/8), not part of N-2";
const INV: &str = "the rule runs and passes through its own entry (invitations_entry_skips_exactly...); the whole run withholds the part so that `hidden` stays skipped: delete this line together with HIDDEN";
const HIDDEN: &str = "needs ALL parts and fails today: an asking AI must not see a sensitive group or an admin group in records, members, rights, log and lists, and the admin-role concept (role book) is missing: card N-4b in checklist/fs-module-group.md";
const RESTORE: &str = "restore answers Changed when the deleted group moved since the deletion: needs the revision stored at the deletion and the fixture mutator touch_deleted, card in checklist/fs-module-group.md";
/// In the order `run_conformance` lists the rules. Only ever delete a line here, when its rule runs.
const PENDING: [Pending; 5] = [
    Pending {
        entry: Entry::Log,
        skip: "restore: Changed (the fixture cannot touch a deleted group)",
        reason: RESTORE,
    },
    Pending {
        entry: Entry::Invitations,
        skip: "invitations: needs GroupInvitations",
        reason: INV,
    },
    Pending {
        entry: Entry::Log,
        skip: "hidden: needs GroupInvitations",
        reason: HIDDEN,
    },
    Pending {
        entry: Entry::Nestings,
        skip: "mirror: the fixture has no Mirroring or directory",
        reason: MIRROR,
    },
    Pending {
        entry: Entry::Nestings,
        skip: "single cycle: the fixture has no Mirroring or directory",
        reason: MIRROR,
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
async fn nestings_entry_skips_exactly_its_pending_rules_and_checks_the_rest() {
    let report = run_group_nestings(&Local(Fx::new().await)).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert_eq!(report.skipped, expected(Some(Entry::Nestings)));
    assert!(
        report.checked > 60,
        "the nesting rules ran: {}",
        report.checked
    );
}

#[tokio::test]
async fn invitations_entry_runs_every_invitation_rule() {
    let report = run_group_invitations(&Local(Fx::new().await.with_invitations())).await;
    assert!(report.failures.is_empty(), "failed: {:#?}", report.failures);
    assert!(report.skipped.is_empty(), "{:#?}", report.skipped);
    assert!(
        report.checked > 20,
        "the invitation rules ran: {}",
        report.checked
    );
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
