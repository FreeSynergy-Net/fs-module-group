//! Why `group.create` was refused in the installed run: the owner "me" had no name (no profile describes her), so the person
//! service answers `people.names.get` for her with a refusal, the group cannot read her human mark and fails closed.
//!
//! Pattern: Scenario test (real person service + real group binary over sockets; given "me" without / with a naming profile).
#![cfg(unix)]

mod wire;

use tokio::task::LocalSet;
use wire::{Services, Wire};

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("fs").tempdir().unwrap()
}

#[test]
fn create_is_refused_while_me_has_no_name_and_passes_once_she_has_one() {
    let d = dir();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, async {
        let services = Services::start(d.path()).await;
        let people = Wire::open(&services.person).await;
        let groups = Wire::open(&services.group).await;
        let before = groups
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        eprintln!("without a name: {before:?}");
        assert!(before.failed, "{before:?}");
        assert_eq!(before.kind, "form-source-forbidden", "{before:?}");
        let named = people
            .invoke(
                "person.profile.create",
                "",
                &[("name", "Mia Owner"), ("describes", "me")],
            )
            .await;
        assert!(!named.failed, "{named:?}");
        let after = groups
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        assert!(!after.failed, "{after:?}");
    });
}
