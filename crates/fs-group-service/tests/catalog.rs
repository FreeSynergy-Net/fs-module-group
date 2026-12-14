//! The files of `catalog/` agree with the contract and with the code: forms.txt, the capability list, the form source level, the
//! commands as the host reads them, the type catalog (golden file), the words in both languages, and every capability is served.
//!
//! Pattern: Contract test + golden file test – the files are the declaration, `fs_kernel_interfaces`/`fs_kernel_module` the contract; `FS_BLESS=1`
//! renews `catalog/types.bin`, nothing else does.

mod common;

use fs_kernel_interfaces::object::Keyed as _;
use std::path::PathBuf;

use common::{Fx, invoke};
use fs_group_service::{
    CREATE_ARGS, DELETE_ARGS, EffectiveMemberType, GET_ARGS, GROUP_TREE_ARGS, GroupType,
    INVITATION_ANSWER_ARGS, INVITATION_LIST_ARGS, INVITATION_MINE_ARGS, INVITATION_REVOKE_ARGS,
    INVITATION_SEND_ARGS, InvitationType, LIST_ARGS, MAY_GROUP, MAY_MEMBER, MAY_SET, MAY_TRASHED,
    MEMBER_ADD_ARGS, MEMBER_EFFECTIVE_ARGS, MEMBER_LIST_ARGS, MEMBER_REMOVE_ARGS, MEMBER_ROLE_ARGS,
    MembershipType, NESTING_ANSWER_ARGS, NESTING_EFFECT_ARGS, NESTING_LIST_ARGS, NESTING_MODE_ARGS,
    NESTING_REMOVE_ARGS, NESTING_REQUEST_ARGS, NESTING_REQUESTS_ARGS, NESTING_WITHDRAW_ARGS,
    NestingRequestType, NestingType, RESTORE_ARGS, SEARCH_ARGS, UPDATE_ARGS, read_type_catalog,
    type_catalog_bytes,
};
use fs_kernel_interfaces::capabilities::{is_known, is_well_formed};
use fs_kernel_interfaces::forms::{Art, find_key};
use fs_kernel_module::{CommandKind, read_commands};
use fs_types::DescribesType as _;
use serde_json::Value;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const FORMS: &str = include_str!("../../../catalog/forms.json");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn commands() -> Vec<Value> {
    json(COMMANDS)["commands"].as_array().unwrap().clone()
}

fn keys() -> Vec<String> {
    commands()
        .iter()
        .map(|c| c["capability"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn the_forms_agree_with_forms_txt() {
    for f in json(FORMS).as_array().unwrap() {
        let key = format!(
            "{}@{}",
            f["name"].as_str().unwrap(),
            f["version"].as_str().unwrap()
        );
        let form = find_key(&key).unwrap_or_else(|| panic!("{key} is no form of schema/forms.txt"));
        for (name, mapped) in f["map"].as_object().unwrap() {
            let channel = form
                .channel(name)
                .unwrap_or_else(|| panic!("{key}: `{name}` is no channel"));
            let fields: Vec<String> = match mapped {
                Value::String(s) => vec![s.clone()],
                Value::Array(a) => a.iter().map(|s| s.as_str().unwrap().to_owned()).collect(),
                _ => panic!("{key}: `{name}`"),
            };
            assert!(
                channel.count.allows(fields.len()),
                "{key}: `{name}` maps {}",
                fields.len()
            );
            if channel.accepts(Art::Command) {
                assert!(
                    fields.iter().all(|c| keys().contains(c)),
                    "{key}: `{name}` maps {fields:?}, no command of commands.json"
                );
            }
        }
        for c in form.required() {
            assert!(
                f["map"].get(&c.name).is_some(),
                "{key}: required channel `{}` is not mapped",
                c.name
            );
        }
    }
}

#[test]
fn the_capability_is_on_the_list_and_the_level_is_the_contracts() {
    assert!(
        is_known("groups") && is_well_formed("groups"),
        "the topic `groups` is the capability of this module"
    );
    assert_eq!(json(COMMANDS)["provides"][0], "groups");
    // Since fs-interfaces 0.6.13 the 11 keys of the groups, memberships and reads are on the list; the keys of nesting and
    // invitations are not yet (a change of THAT repo); red when they are known.
    for k in [
        "group.create",
        "group.update",
        "group.delete",
        "group.restore",
        "group.member.add",
        "group.member.role",
        "group.member.remove",
        "group.get",
        "group.list",
        "group.search",
        "group.member.list",
    ] {
        assert!(is_known(k), "`{k}` is on the list of fs-interfaces 0.6.13");
    }
    let unknown: Vec<String> = keys().into_iter().filter(|k| !is_known(k)).collect();
    assert_eq!(
        unknown,
        [
            "nesting.request",
            "nesting.effect",
            "nesting.list",
            "nesting.requests",
            "nesting.answer",
            "nesting.withdraw",
            "nesting.mode",
            "nesting.remove",
            "group.ancestors",
            "group.descendants",
            "member.effective",
            "invitation.send",
            "invitation.list",
            "invitation.mine",
            "invitation.answer",
            "invitation.revoke"
        ],
        "pending"
    );
    assert_eq!(
        json(COMMANDS)["form_source_level"].as_u64(),
        Some(u64::from(fs_kernel_interfaces::forms::FORM_SOURCE_LEVEL))
    );
    read_commands(COMMANDS, |_| CommandKind::Record).expect("the host reads the commands");
}

#[test]
fn the_argument_lists_are_the_parameters_of_the_file() {
    let names = |k: &str| -> Vec<String> {
        let c = commands()
            .into_iter()
            .find(|c| c["capability"] == k)
            .unwrap();
        c["params"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["path"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("group.get"), GET_ARGS);
    assert_eq!(names("group.list"), LIST_ARGS);
    assert_eq!(names("group.search"), SEARCH_ARGS);
    assert_eq!(names("group.member.list"), MEMBER_LIST_ARGS);
    assert_eq!(names("group.create"), CREATE_ARGS);
    assert_eq!(names("group.update"), UPDATE_ARGS);
    assert_eq!(names("group.delete"), DELETE_ARGS);
    assert_eq!(names("group.restore"), RESTORE_ARGS);
    assert_eq!(names("group.member.add"), MEMBER_ADD_ARGS);
    assert_eq!(names("group.member.role"), MEMBER_ROLE_ARGS);
    assert_eq!(names("group.member.remove"), MEMBER_REMOVE_ARGS);
    assert_eq!(names("nesting.request"), NESTING_REQUEST_ARGS);
    assert_eq!(names("nesting.effect"), NESTING_EFFECT_ARGS);
    assert_eq!(names("nesting.list"), NESTING_LIST_ARGS);
    assert_eq!(names("nesting.requests"), NESTING_REQUESTS_ARGS);
    assert_eq!(names("nesting.answer"), NESTING_ANSWER_ARGS);
    assert_eq!(names("nesting.withdraw"), NESTING_WITHDRAW_ARGS);
    assert_eq!(names("nesting.mode"), NESTING_MODE_ARGS);
    assert_eq!(names("nesting.remove"), NESTING_REMOVE_ARGS);
    assert_eq!(names("group.ancestors"), GROUP_TREE_ARGS);
    assert_eq!(names("group.descendants"), GROUP_TREE_ARGS);
    assert_eq!(names("member.effective"), MEMBER_EFFECTIVE_ARGS);
    assert_eq!(names("invitation.send"), INVITATION_SEND_ARGS);
    assert_eq!(names("invitation.list"), INVITATION_LIST_ARGS);
    assert_eq!(names("invitation.mine"), INVITATION_MINE_ARGS);
    assert_eq!(names("invitation.answer"), INVITATION_ANSWER_ARGS);
    assert_eq!(names("invitation.revoke"), INVITATION_REVOKE_ARGS);
}

#[tokio::test]
async fn every_capability_of_the_file_is_served_and_nothing_else_is() {
    let fx = Fx::new().await;
    for key in keys() {
        let said = invoke(&fx.core, &fx.me, &key, "", &[]).await;
        // An empty call is refused for its arguments, never as "no such command".
        let kind = said.err().map(|r| r.kind().key().to_owned());
        assert_ne!(
            kind.as_deref(),
            Some("unknown-command"),
            "{key} is declared but not served"
        );
    }
    let none = invoke(&fx.core, &fx.me, "group.nothing", "", &[]).await;
    assert_eq!(none.unwrap_err().kind().key(), "unknown-command");
    for offered in MAY_SET
        .iter()
        .chain(&MAY_GROUP)
        .chain(&MAY_TRASHED)
        .chain(&MAY_MEMBER)
    {
        assert!(
            keys().iter().any(|k| k == offered),
            "{offered} is offered on rows but is no command"
        );
    }
}

fn file() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../catalog/types.bin")
}

#[test]
fn types_bin_is_what_the_code_writes_and_reads_back() {
    let bytes = type_catalog_bytes();
    if std::env::var_os("FS_BLESS").is_some() {
        std::fs::write(file(), &bytes).unwrap();
    }
    assert!(
        std::fs::read(file()).expect("catalog/types.bin is missing: FS_BLESS=1 creates it")
            == bytes,
        "types.bin differs: FS_BLESS=1 renews it"
    );
    let registry = read_type_catalog(&bytes).unwrap();
    for (name, described) in [
        ("Group", GroupType::describe()),
        ("Membership", MembershipType::describe()),
        ("Nesting", NestingType::describe()),
        ("NestingRequest", NestingRequestType::describe()),
        ("Invitation", InvitationType::describe()),
        ("EffectiveMember", EffectiveMemberType::describe()),
    ] {
        let read = registry
            .get(name)
            .unwrap_or_else(|| panic!("the type {name}"));
        assert_eq!(read.fields.len(), described.fields.len());
    }
    assert!(read_type_catalog(&bytes[..bytes.len() / 2]).is_err());
}
