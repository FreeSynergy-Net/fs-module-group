//! Who may: the rules and the declaration of the module, asked directly (the door asks both before the core sees a command).
//!
//! Pattern: Scenario test over the Strategy `GroupRules` and the `Declaration` of `catalog/commands.json`.

mod common;

use fs_kernel_interfaces::object::Keyed as _;
use std::collections::BTreeSet;

use common::{Fx, ctx, invoke};
use fs_group_service::{GroupCore, GroupRules, NOT_A_PERSON, NOT_THE_OWNER};
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_group_directory::groups::shared::BasicValue as _;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_interfaces::decision::{Decide as _, Ruling, Why as _};
use fs_kernel_interfaces::module::RightsRules as _;
use fs_kernel_interfaces::module::{
    Actor, Ask, Caller, Connection, Context, ModuleCore as _, ModuleRead as _,
};
use fs_kernel_interfaces::object::CheckedName as _;
use fs_kernel_interfaces::object::ProfileRef;

const WRITES: [&str; 15] = [
    "group.create",
    "group.update",
    "group.delete",
    "group.restore",
    "group.member.add",
    "group.member.role",
    "group.member.remove",
    "nesting.request",
    "nesting.answer",
    "nesting.withdraw",
    "nesting.mode",
    "nesting.remove",
    "invitation.send",
    "invitation.answer",
    "invitation.revoke",
];

fn seat(actor: Actor, who: &PersonRef) -> (Context, Connection) {
    let connection = Connection::new();
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    let cx = Context::from_connection(caller, actor, who.clone()).over(&connection);
    (cx, connection)
}

fn reason(rules: &GroupRules, who: &Context, command: &str) -> Option<String> {
    let ask = Ask::new(who, command, None, fs_kernel_types::Utc::from_millis(0));
    match rules.decide(&ask) {
        Ruling::Yes(_) => None,
        Ruling::No(denied) => Some(denied.code().as_str().to_owned()),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn only_the_owner_in_person_may() {
    let fx = Fx::new().await;
    let rules = GroupRules::new(fx.me.clone());
    let (owner, _a) = seat(Actor::Person, &fx.me);
    let (bot, _b) = seat(Actor::Bot, &fx.me);
    let (run, _c) = seat(Actor::Person, &fx.me);
    let run = run.in_run(ProfileRef::named("test").expect("a name"));
    let other = fx.people.human("Sam Stranger");
    let (stranger, _d) = seat(Actor::Person, &other);
    for command in WRITES
        .into_iter()
        .chain(["group.list", "group.member.list"])
    {
        assert_eq!(reason(&rules, &owner, command), None, "{command}");
        assert_eq!(reason(&rules, &bot, command).as_deref(), Some(NOT_A_PERSON));
        assert_eq!(reason(&rules, &run, command).as_deref(), Some(NOT_A_PERSON));
        assert_eq!(
            reason(&rules, &stranger, command).as_deref(),
            Some(NOT_THE_OWNER)
        );
    }
    assert!(rules.hidden(&run, "", "").is_some(), "a run reads nothing");
}

#[tokio::test]
async fn every_write_is_declared_for_people_only_and_no_read_is() {
    let fx = Fx::new().await;
    let declared = fx.core.declared();
    let people_only: BTreeSet<&str> = declared
        .keys()
        .filter(|k| declared.get(k).is_some_and(|f| f.human_only))
        .collect();
    assert_eq!(people_only, BTreeSet::from(WRITES));
    let (bot, _a) = seat(Actor::Bot, &fx.me);
    let (run, _b) = seat(Actor::Person, &fx.me);
    let run = run.in_run(ProfileRef::named("test").expect("a name"));
    for command in WRITES {
        for who in [&bot, &run] {
            let said = declared.admit(command, who).unwrap_err();
            assert_eq!(said.status().code(), 403, "{command}");
        }
    }
}

#[tokio::test]
async fn no_change_has_a_command_to_take_back() {
    let fx = Fx::new().await;
    let group = fx.make("Kept", Visibility::Members).await;
    let id = fs_group_service::record_id(group.id);
    for change in [id.as_str(), "", "no-change"] {
        assert_eq!(
            fx.core.command_of(&ctx(&fx.me), change).await.unwrap(),
            None
        );
    }
}

/// The module as a linked program gets it has nobody to ask for people: nobody is added, nothing is made up.
#[tokio::test]
async fn without_the_people_nobody_is_added() {
    let fx = Fx::new().await;

    let ben = fx.people.human("Ben");
    let groups = std::sync::Arc::new(
        fs_group::LocalGroups::open(
            ":memory:",
            fx.me.clone(),
            fs_group::Clock::system(),
            fx.people.clone(),
            fx.people.clone(),
        )
        .await
        .unwrap(),
    );
    let core = GroupCore::local(groups, fx.people.clone(), Box::new(common::AllowAll));
    let made = invoke(&core, &fx.me, "group.create", "", &[("name", "Own")])
        .await
        .unwrap();
    let profile = ben.id.canonical();
    let said = invoke(
        &core,
        &fx.me,
        "group.member.add",
        &made.record,
        &[("person", &profile)],
    )
    .await
    .unwrap_err();
    assert_eq!(
        (said.kind().key(), said.status().code()),
        ("people-unavailable", 503)
    );
    assert!(
        said.detail()
            .starts_with("no way to the people: the person module is not linked"),
        "the refusal names the cause: {}",
        said.detail()
    );
}

/// Every command of the catalog has a rule, and a command that is not in it has none: the rules are fail closed.
#[tokio::test]
async fn every_command_of_the_catalog_has_a_rule_and_an_unknown_one_is_denied() {
    let fx = Fx::new().await;
    let rules = GroupRules::new(fx.me.clone());
    let (owner, _a) = seat(Actor::Person, &fx.me);
    let (bot, _b) = seat(Actor::Bot, &fx.me);
    let other = fx.people.human("Sam Stranger");
    let (stranger, _c) = seat(Actor::Person, &other);
    let declared = fx.core.declared();
    let keys: Vec<&str> = declared.keys().collect();
    assert!(
        keys.len() >= 27,
        "the declaration holds the nesting and invitation commands"
    );
    for command in keys {
        assert_eq!(reason(&rules, &owner, command), None, "{command}");
        assert_eq!(
            reason(&rules, &bot, command).as_deref(),
            Some(NOT_A_PERSON),
            "{command}"
        );
        assert_eq!(
            reason(&rules, &stranger, command).as_deref(),
            Some(NOT_THE_OWNER),
            "{command}"
        );
    }
    for unknown in ["nesting.nothing", "invitation.", ""] {
        assert_eq!(
            reason(&rules, &owner, unknown).as_deref(),
            Some(fs_group_service::NO_RULE),
            "{unknown:?}"
        );
    }
}
