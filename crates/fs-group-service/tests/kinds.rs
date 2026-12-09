//! The kit rows for the kinds `group` and `membership`: what `commands.json` declares as kinds, and that the field that names a group
//! is a text of its type.
//!
//! Pattern: Contract test (the rows of `fs-module`), like the kind `people` of the module person.

use fs_group_service::type_registry;
use fs_interfaces::function_sets::FunctionSets;
use fs_module::{CommandKind, check_kind_names, check_sets, read_commands, read_kinds};

const COMMANDS: &str = include_str!("../../../catalog/commands.json");

#[test]
fn the_kinds_keep_the_kit_rows() {
    let kinds = read_kinds(COMMANDS).unwrap();
    let commands = read_commands(COMMANDS, |_| CommandKind::Record).unwrap();
    assert_eq!(kinds.len(), 2);
    let group = &kinds[0];
    assert_eq!(group.object.as_deref(), Some("Group"));
    assert_eq!(group.names.as_deref(), Some("name"));
    let membership = &kinds[1];
    assert_eq!(membership.object.as_deref(), Some("Membership"));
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
}
