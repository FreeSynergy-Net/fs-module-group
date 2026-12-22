//! S1 of CUT-group-hybrid: the host reads the sheet of this module (`catalog/commands.json`) and the kind `group` has exactly the generic
//! words the sheet leaves it. Pattern: Conformance kit (read the sheet through the host's own reader, then the declared words).

use fs_object_host::{JsonSheet, SheetSource, facts_of};

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const FORMS: &str = include_str!("../../../catalog/forms.json");

fn keys() -> Vec<String> {
    JsonSheet::new("group", COMMANDS, FORMS)
        .kinds()
        .expect("the host reads the sheet of the group module")
        .iter()
        .flat_map(|k| facts_of(k).expect("facts"))
        .map(|f| f.key.to_string())
        .collect()
}

#[test]
fn the_host_reads_the_sheet_and_hosts_the_kind_group() {
    let kinds = JsonSheet::new("group", COMMANDS, FORMS)
        .kinds()
        .expect("the host reads the sheet");
    assert!(!kinds.is_empty(), "the sheet hosts a kind");
}

/// The sheet declares `group.delete` and `group.restore` as commands of the module (G-a of the cut: the owner deletes, open nesting
/// requests are withdrawn, a restore re-checks the edges), so the host serves no generic word under those keys. Host 0.3.3 makes `facts_of`
/// leave them out (C5, 22.12.); until then the host still lists them and a native with that key does not start.
#[test]
fn delete_and_restore_are_the_natives_of_the_module_not_generic_words() {
    let keys = keys();
    for word in ["group.delete", "group.restore"] {
        assert!(
            !keys.iter().any(|k| k == word),
            "{word} is native: {keys:?}"
        );
    }
}

/// Create and update are native too (Advisor1, 23.12.): the sheet declares all four write words as commands of the module, so the host serves
/// no generic word for the kind `group`; each generic word returns when its hand handler goes (one card per word).
#[test]
fn create_and_update_are_natives_too() {
    let keys = keys();
    for word in ["group.create", "group.update"] {
        assert!(
            !keys.iter().any(|k| k == word),
            "{word} is native: {keys:?}"
        );
    }
}

/// The four natives are declared in the sheet with the facts that keep them at least as strict as the generic words they replace: every
/// one `human_only`, delete with its question (host gate `host.start.native-weaker`).
#[test]
fn the_four_natives_are_declared_human_only() {
    let sheet: serde_json::Value = serde_json::from_str(COMMANDS).expect("the sheet is json");
    for word in [
        "group.create",
        "group.update",
        "group.delete",
        "group.restore",
    ] {
        let command = sheet["commands"]
            .as_array()
            .expect("commands")
            .iter()
            .find(|c| c["capability"] == word)
            .unwrap_or_else(|| panic!("{word} is declared in the sheet"));
        assert_eq!(command["human_only"], true, "{word} keeps human_only");
    }
}
