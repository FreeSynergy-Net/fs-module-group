//! The kit rows for the kinds `group` and `membership`: what `commands.json` declares as kinds, and that the field that names a group
//! is a text of its type.
//!
//! Pattern: Contract test (the rows of `fs-kernel-module`), like the kind `people` of the module person.

use fs_group_service::type_registry;
use fs_kernel_interfaces::function_sets::FunctionSets;
use fs_kernel_interfaces::object::CheckedName;
use fs_kernel_module::{
    CommandKind, UnsaidField, check_kind_names, check_param_fields, check_sets, read_commands,
    read_kinds,
};
use fs_kernel_types::BasicType;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");

#[test]
fn the_kinds_keep_the_kit_rows() {
    let kinds = read_kinds(COMMANDS).unwrap();
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).unwrap();
    assert_eq!(kinds.len(), 5);
    let group = &kinds[0];
    assert_eq!(
        group.object.as_ref().map(CheckedName::as_str),
        Some("Group")
    );
    assert_eq!(group.names.as_deref(), Some("name"));
    let membership = &kinds[1];
    assert_eq!(
        membership.object.as_ref().map(CheckedName::as_str),
        Some("Membership")
    );
    let objects: Vec<_> = kinds[2..]
        .iter()
        .map(|k| k.object.as_ref().map(CheckedName::as_str))
        .collect();
    assert_eq!(
        objects,
        [Some("Nesting"), Some("NestingRequest"), Some("Invitation")]
    );
    assert_eq!(
        membership.names, None,
        "a membership has no name of its own"
    );
    let types = type_registry();
    let field_of = |object: &str, field: &str| {
        let t = types.get(object)?;
        t.fields.iter().find(|f| f.name == field).cloned()
    };
    assert_eq!(check_kind_names(&kinds, field_of), []);
    assert_eq!(check_sets(&kinds, &commands, &FunctionSets::shipped()), []);
    // The row for the declared `field` of a parameter: no parameter is spelled like a field of its kind without saying so.
    let names_in = |kind: &str| {
        type_registry()
            .get(kind)
            .map(|t| t.fields.iter().map(|f| f.name.clone()).collect())
            .unwrap_or_default()
    };
    assert_eq!(
        check_param_fields(&commands, names_in),
        Vec::<UnsaidField>::new()
    );
}

fn field_of(object: &str, name: &str) -> fs_kernel_types::FieldDescription {
    type_registry()
        .get(object)
        .and_then(|t| t.fields.iter().find(|f| f.name == name).cloned())
        .unwrap_or_else(|| panic!("{object}.{name} is not described"))
}

fn said(text: &str, id: &str) -> bool {
    text.lines().any(|l| l.starts_with(&format!("{id} = ")))
}

#[test]
fn who_targets_a_person_and_role_and_state_are_choices_with_words_in_both_languages() {
    let who = field_of("Membership", "who");
    assert_eq!(who.basic, BasicType::Reference);
    assert_eq!(who.target, "Person");
    let role = field_of("Membership", "role");
    assert_eq!(role.basic, BasicType::Choice);
    assert_eq!(role.choices, ["owner", "manager", "member"]);
    let state = field_of("Group", "state");
    assert_eq!(state.basic, BasicType::Choice);
    assert_eq!(state.choices, ["trash"]);
    for (field, choices) in [(&role, &role.choices), (&state, &state.choices)] {
        for c in choices {
            let id = format!("{}.{c}", field.label);
            assert!(said(EN, &id) && said(DE, &id), "{id} is not said en and de");
        }
    }
}

#[test]
fn the_role_choices_of_the_commands_use_the_words_of_the_describe_side() {
    let json: serde_json::Value = serde_json::from_str(COMMANDS).unwrap();
    let mut seen = 0;
    for c in json["commands"].as_array().unwrap() {
        for p in c["params"].as_array().into_iter().flatten() {
            if p["path"] == "role" {
                for ch in p["choices"].as_array().unwrap() {
                    let value = ch["value"].as_str().unwrap();
                    assert_eq!(ch["label"], format!("membership.role.{value}"));
                    seen += 1;
                }
            }
        }
    }
    assert_eq!(
        seen, 6,
        "three commands (add, change, invite), two assignable roles each"
    );
    assert!(!EN.contains("group.choice.role") && !DE.contains("group.choice.role"));
}
