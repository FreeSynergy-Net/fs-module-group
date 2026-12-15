//! The group module linked with the REAL module person in one program: the names and the human mark come over the read link of a
//! listed neighbour (`readable_by ["group"]` in the person, `reads()` in the group), and the name of a person is shown to the owner
//! and passed on to nobody (card C-4).
//!
//! Pattern: Scenario test through the composition root (`hold_linked`): the real person maker and the real group maker, one
//! `LocalSet` thread; the owner makes a profile with her name, makes a group, adds herself. Counter-proof: a router without a link
//! gives no route (`NoPeople`, fail closed).
#![cfg(unix)]

mod wire;

use std::io;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use fs_group_service::LinkedRoute;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
use fs_kernel_interfaces::object::{Registry, Router};
use fs_rpc::{Composition, FixedActor, Hold, Maker, hold_linked, own_user_id};
use futures::FutureExt as _;

use wire::{Row, Wire, field};

const NAME: &str = "Mia Owner";
const ROWS: &str = "rows@1.0.0";
const LIMIT: Duration = Duration::from_secs(20);

fn held(root: &Path) -> std::collections::BTreeMap<String, Hold> {
    let mut makers: Registry<dyn Maker> = Registry::new();
    makers.register(fs_person_service::maker()).unwrap();
    makers.register(fs_group_service::maker()).unwrap();
    let root = root.to_owned();
    // Since person 0.7.0 a start never births "me": the anchor is made before the first start.
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(wire::seed_me(&root.join("person")));
    let composition = Composition::new("person", move |key| root.join(key))
        .as_os_user(own_user_id().unwrap())
        .with_link_actor("person", FixedActor(Actor::Person))
        .with_link_actor("group", FixedActor(Actor::Person));
    hold_linked(composition, Arc::new(makers)).unwrap()
}

fn call<T: Send + 'static, F>(hold: &Hold, job: impl FnOnce(Wire) -> F + Send + 'static) -> T
where
    F: std::future::Future<Output = T> + 'static,
{
    let job: fs_rpc::Job<T> = Box::new(move |client| {
        let wire = Wire(form_source::Client { client }, Box::new(()));
        job(wire).map(Ok).boxed_local()
    });
    hold.call(job, LIMIT).unwrap()
}

/// What the group answered for every read it has, by scope.
type Seen = Vec<(String, Vec<Row>)>;

const SCOPES: [&str; 7] = [
    "groups",
    "nestings",
    "nesting-requests",
    "effective",
    "invitations",
    "invitations-mine",
    "ancestors",
];

/// The scopes that name a group.
const WITH_GROUP: [&str; 5] = [
    "nestings",
    "nesting-requests",
    "effective",
    "ancestors",
    "invitations",
];

fn files_under(dir: &Path, out: &mut Vec<Vec<u8>>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(std::fs::read(&path).unwrap_or_default());
        }
    }
}

fn holds_name(bytes: &[u8]) -> bool {
    bytes.windows(NAME.len()).any(|w| w == NAME.as_bytes())
}

#[test]
fn the_group_reads_names_and_the_human_mark_over_the_link_and_passes_the_name_on_to_nobody() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let holds = held(dir.path());
    let (person, group) = (&holds["person"], &holds["group"]);

    let made = call(person, |people| async move {
        let args = [("name", NAME), ("describes", "me")];
        people.invoke("person.profile.create", "", &args).await
    });
    assert!(!made.failed, "{made:?}");

    let (gid, owner, members) = call(group, |groups| async move {
        let made = groups
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        assert!(!made.failed, "{made:?}");
        let scope = format!("members?group={}", made.record);
        let rows = groups.page(ROWS, &scope).await;
        let owner = field(&rows[0], "who").unwrap().to_owned();
        // the owner adds her own account: the name step and the human gate both read the module person over the link
        let again = groups
            .invoke(
                "group.member.add",
                "",
                &[("group", &made.record), ("person", &owner)],
            )
            .await;
        assert!(!again.failed, "{again:?}");
        (made.record, owner, rows)
    });
    // the name is SHOWN to the asker, in the one field made for it
    assert_eq!(field(&members[0], "person"), Some(NAME), "{members:?}");
    assert!(owner.starts_with("urn:"), "{owner}");

    // C-4: every other answer of the group is without the name, and so is everything the group keeps
    let seen: Seen = call(group, move |groups| async move {
        let mut seen = Vec::new();
        for scope in SCOPES {
            let asked = if WITH_GROUP.contains(&scope) {
                let side = match scope {
                    "nestings" => "&side=child",
                    "nesting-requests" => "&direction=incoming",
                    _ => "",
                };
                format!("{scope}?group={gid}{side}")
            } else {
                scope.to_owned()
            };
            seen.push((scope.to_owned(), groups.page(ROWS, &asked).await));
        }
        seen.push((
            "members-after".to_owned(),
            groups.page(ROWS, &format!("members?group={gid}")).await,
        ));
        seen
    });
    for (scope, rows) in &seen {
        // the name of a person is the field `person` of a row of PEOPLE (the members, the effective members), nowhere else
        let of_people = ["members-after", "effective"].contains(&scope.as_str());
        let values = rows.iter().flat_map(|r| r.1.iter());
        let named = values.clone().filter(|(_, v)| v.contains(NAME));
        assert_eq!(named.clone().count() > 0, of_people, "{scope}: {rows:?}");
        assert!(
            named.clone().all(|(k, _)| k == "person"),
            "{scope}: {rows:?}"
        );
        assert!(
            rows.iter().all(|r| !r.0.contains(NAME)),
            "the name is no record id: {rows:?}"
        );
    }
    drop(holds);
    let mut kept = Vec::new();
    files_under(&dir.path().join("group"), &mut kept);
    assert!(!kept.is_empty(), "the group keeps a store");
    assert!(
        kept.iter().all(|f| !holds_name(f)),
        "the group stored a display name"
    );
}

#[test]
fn a_router_without_a_link_gives_no_route() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let route = tokio::task::LocalSet::new().block_on(&runtime, async {
        LinkedRoute::connect(Rc::new(Router::new())).await
    });
    assert!(route.is_none(), "no neighbour, no way to people");
    let _: io::Result<()> = Ok(());
}

/// 0.3.1 had these public types `UnwindSafe` and `RefUnwindSafe`; a route that is not would be a semver break.
#[test]
fn the_public_adapters_stay_unwind_safe() {
    fn assert_unwind_safe<T: std::panic::UnwindSafe + std::panic::RefUnwindSafe>() {}
    assert_unwind_safe::<fs_group_service::PersonFactsClient>();
    assert_unwind_safe::<fs_group_service::PersonNames>();
    assert_unwind_safe::<fs_group_service::LinkedRoute>();
    assert_unwind_safe::<fs_group_service::SocketRoute>();
    assert_unwind_safe::<fs_group_service::PersonPlace>();
}
