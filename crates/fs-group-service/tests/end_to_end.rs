//! The group module over the SOCKET against the REAL person service (S4 of the review of G5, T1 of G6): the real
//! person service (in the process of the test) and the REAL binary of this module (a child process that finds the person service the way
//! the system does, over `XDG_RUNTIME_DIR`); a client speaks fs-rpc. The names of the members come from the person
//! service, not from a `FakePeople`.
//!
//! Pattern: Scenario test (given the two services in a temporary folder, when a person makes a profile and the owner makes a group
//! and tries to add her, then the person service says what it knows of her and the group answers; the group goes to the trash and back).
#![cfg(unix)]

mod wire;

use fs_objects::{By, TursoStore};
use fs_person::{MeRepo, NewProfile, PersonStore, ProfileWrite};
use tokio::task::LocalSet;

use wire::{Services, Wire, field};

const ROWS: &str = "rows@1.0.0";
const PERSON_RECORD: &str = "single-record@1.3.0";
/// The account Ana's profile describes: the person the group service asks about (a profile id is no person).
const ANA: &str = "urn:uuid:01a2610b-0000-7000-8000-00000000a0a0";

fn dir() -> tempfile::TempDir {
    tempfile::Builder::new().prefix("fs").tempdir().unwrap()
}

#[test]
#[ignore = "needs the REAL person service with people.names.get/find built on the 0.7.0 stack: fs-module-person unreviewed/person-names (0.6.7, names served) is on the 0.6 stack and person-070-adopt does not serve names yet; re-enable when the person module 0.7.0 with people.names.* builds (K1)"]
#[allow(clippy::too_many_lines)] // one scenario over two real services, told in order
fn a_group_lives_over_the_socket_with_the_real_names_of_the_person_service() {
    let d = dir();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, async {
        // The first start births "me"; then the services end, Ana is put in the store, and they start again.
        Services::start(d.path()).await.stop().await;
        let ana_profile = seed_ana(&d.path().join("person-data")).await;
        let services = Services::start(d.path()).await;
        let people = Wire::open(&services.person).await;
        // "me" is the anchor; the profile that describes her carries her name.
        let me = people
            .invoke(
                "person.profile.create",
                "",
                &[("name", "Mia Owner"), ("describes", "me")],
            )
            .await;
        assert!(!me.failed, "{me:?}");
        let groups = Wire::open(&services.group).await;

        // Ana: a profile that describes her account, put in the store before the start, without a mark.

        let made = groups
            .invoke("group.create", "", &[("name", "Garden club")])
            .await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(made.text, "group-created");
        let gid = made.record;

        // The real person service 0.6.1 answers `person.facts` from the kind a record states: the owner's `me` says `core.human`
        // from its birth (`agent=no`), every other account stays `agent=unknown` until the owner marks it. The group takes the
        // NAME and the existence of a member from the person route (the account), the human mark from `person.facts`, with the
        // same account; it fails closed.
        let scope = format!("members?group={gid}");
        let rows0 = groups.page(ROWS, &scope).await;
        assert_eq!(rows0.len(), 1, "{rows0:?}");
        let owner = field(&rows0[0], "who").unwrap().to_owned();
        // (a) the member list shows the REAL name of the owner (from `people.get`'s route), not her reference
        assert_eq!(
            field(&rows0[0], "person"),
            Some("Mia Owner"),
            "(a) {rows0:?}"
        );
        let add = |group: String, person: String| {
            let groups = &groups;
            async move {
                groups
                    .invoke(
                        "group.member.add",
                        "",
                        &[("group", &group), ("person", &person)],
                    )
                    .await
            }
        };

        // THE PERSON SERVICE 0.6.1, over its real socket. `person.facts` is asked about an ACCOUNT (a profile id is no person).
        let facts = people.invoke("person.facts", &owner, &[]).await;
        assert_eq!(facts.text, "agent=no supervised=unknown", "{facts:?}");
        let facts = people.invoke("person.facts", ANA, &[]).await;
        assert_eq!(facts.text, "agent=unknown supervised=unknown", "{facts:?}");
        // `people.get` knows both accounts (the same reference the group uses), and no profile id
        for account in [owner.as_str(), ANA] {
            let known = people.invoke("people.get", account, &[]).await;
            assert!(!known.failed && known.record == account, "{known:?}");
        }
        assert!(people.invoke("people.get", &ana_profile, &[]).await.failed);

        // (a) the owner's `me` account is added: it passes the name step (the person route knows it) and the human gate (`agent=no`).
        // The lib lets the owner also hold a plain membership; it leaves again at once so that the rest counts one member.
        let again = add(gid.clone(), owner.clone()).await;
        assert!(!again.failed, "(a) {again:?}");
        assert_eq!(again.text, "member-added", "(a) {again:?}");
        let left = groups
            .invoke("group.member.remove", &again.record, &[])
            .await;
        assert!(!left.failed, "(a) leave {left:?}");

        // (b) another account without a mark is unknown: refused by the human gate (not by the name step: she has a name).
        let answer = add(gid.clone(), ANA.to_owned()).await;
        assert!(answer.failed, "(b) {answer:?}");
        assert_eq!(answer.kind, "form-source-rejected", "(b) {answer:?}");
        // the id of her PROFILE is no person: unknown at the name step
        let answer = add(gid.clone(), ana_profile.clone()).await;
        assert!(answer.failed, "(b2) {answer:?}");
        assert_eq!(answer.kind, "form-source-unknown-record", "(b2) {answer:?}");
        let current =
            |rows: &[wire::Row]| rows.iter().filter(|r| field(r, "until").is_none()).count();
        assert_eq!(
            current(&groups.page(ROWS, &scope).await),
            1,
            "only the owner"
        );

        // (c) the owner marks Ana human through the real person service (`actor.kind.change`, with the revision she saw): the
        // facts say `no` and now she is added; the list shows her real name.
        let rev = people.revision_of(PERSON_RECORD, &ana_profile).await;
        let marked = people
            .invoke_if(
                "actor.kind.change",
                &ana_profile,
                &[("to", "core.human"), ("reason", "the owner knows her")],
                &rev,
            )
            .await;
        assert!(!marked.failed, "(c) mark {marked:?}");
        let facts = people.invoke("person.facts", ANA, &[]).await;
        assert_eq!(facts.text, "agent=no supervised=unknown", "(c) {facts:?}");
        let added = add(gid.clone(), ANA.to_owned()).await;
        assert!(!added.failed, "(c) {added:?}");
        let rows = groups.page(ROWS, &scope).await;
        assert_eq!(current(&rows), 2, "(c) {rows:?}");
        let ana_row = rows
            .iter()
            .find(|r| field(r, "who") == Some(ANA))
            .expect("Ana is a member");
        assert_eq!(field(ana_row, "person"), Some("Ana Real"), "(c) {rows:?}");
        assert_eq!(field(ana_row, "role"), Some("member"));
        let membership = ana_row.0.clone();

        // (d) she leaves; human -> ai is allowed (the facts say `yes`) and she is NOT added again; ai -> human is refused by the
        // person service.
        let left = groups.invoke("group.member.remove", &membership, &[]).await;
        assert!(!left.failed, "(d) leave {left:?}");
        let rev = people.revision_of(PERSON_RECORD, &ana_profile).await;
        let to_ai = people
            .invoke_if(
                "actor.kind.change",
                &ana_profile,
                &[("to", "core.ai"), ("reason", "turned out to be a bot")],
                &rev,
            )
            .await;
        assert!(!to_ai.failed, "(d) mark {to_ai:?}");
        let facts = people.invoke("person.facts", ANA, &[]).await;
        assert_eq!(facts.text, "agent=yes supervised=unknown", "(d) {facts:?}");
        let answer = add(gid.clone(), ANA.to_owned()).await;
        assert!(answer.failed, "(d) {answer:?}");
        assert_eq!(answer.kind, "form-source-rejected", "(d) {answer:?}");
        let rev = people.revision_of(PERSON_RECORD, &ana_profile).await;
        let back_to_human = people
            .invoke_if(
                "actor.kind.change",
                &ana_profile,
                &[("to", "core.human"), ("reason", "try to undo")],
                &rev,
            )
            .await;
        assert!(back_to_human.failed, "(d) ai -> human {back_to_human:?}");
        let facts = people.invoke("person.facts", ANA, &[]).await;
        assert_eq!(facts.text, "agent=yes supervised=unknown", "(d) {facts:?}");
        let answer = add(gid.clone(), ANA.to_owned()).await;
        assert!(answer.failed, "(d) {answer:?}");

        // The list shows the owner only (Ana is a former member).
        let rows = groups.page(ROWS, &scope).await;
        let current: Vec<_> = rows
            .iter()
            .filter(|r| field(r, "until").is_none())
            .collect();
        assert_eq!(current.len(), 1, "{rows:?}");
        assert_eq!(field(current[0], "role"), Some("owner"));

        // The trash and back.
        let gone = groups.invoke("group.delete", &gid, &[]).await;
        assert!(!gone.failed, "{gone:?}");
        assert_eq!(gone.text, "group-deleted");
        assert_eq!(groups.page(ROWS, "groups").await.len(), 0);
        let back = groups.invoke("group.restore", &gid, &[]).await;
        assert!(!back.failed, "{back:?}");
        assert_eq!(back.text, "group-restored");
        let shown = groups.page(ROWS, "groups").await;
        assert_eq!(shown.len(), 1);
        assert_eq!(field(&shown[0], "name"), Some("Garden club"));

        // Counter-proof: a person the person service does not know is not added (nothing is made up); the group is unchanged.
        let stranger = "urn:uuid:11111111-2222-4333-8444-555555555555";
        let refused = groups
            .invoke(
                "group.member.add",
                "",
                &[("group", &gid), ("person", stranger)],
            )
            .await;
        assert!(refused.failed, "{refused:?}");
        // unknown to the person route: "no such person", never the human gate and never a made-up name
        assert_eq!(refused.kind, "form-source-unknown-record", "{refused:?}");
        let rows = groups.page(ROWS, &scope).await;
        assert_eq!(
            rows.iter().filter(|r| field(r, "until").is_none()).count(),
            1,
            "only the owner"
        );

        drop((people, groups));
        services.stop().await;
    });
}

/// A person with an account the owner did not make over the socket: the command `person.profile.create` takes only `describes=me`,
/// so a profile that describes another account is put into the store of the person service before it starts (as an account
/// directory will do later). The profile carries no mark.
async fn seed_ana(data: &std::path::Path) -> String {
    std::fs::create_dir_all(data).unwrap();
    std::fs::set_permissions(data, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let repo = PersonStore(TursoStore::open(data.join("objects.db")).await.unwrap());
    let me = repo.me().await.unwrap().expect("the first start made me");
    let by = By::new(me.urn(), me.person_ref());
    let mut ana = NewProfile::named("Ana Real");
    ana.describes = Some(ANA.to_owned());
    let made = repo.create_profile(&by, ana).await.unwrap();
    format!("urn:uuid:{}", made.id)
}
