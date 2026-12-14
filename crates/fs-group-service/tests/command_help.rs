//! Every command of the shipped `catalog/commands.json` has the help the starter demands, so the host never refuses the set with
//! `command-help`.
//!
//! Pattern: Contract test – the rule is copied from the host reader (fs-kernel-starter, `registry/read.rs`, `parse`): per command a
//! `help` object with a `topic` and `text.en` and `text.de`, all text. It is also demanded here that none of the three is empty.

use serde_json::Value;

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const EMBEDDED: &str = include_str!("../data/commands.json");

/// The starter's rule for one command (text at each place), plus non-empty.
fn help_is_valid(c: &Value) -> bool {
    let text = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };
    let Some(h) = c.get("help") else { return false };
    text(h.get("topic"))
        && text(h.get("text").and_then(|t| t.get("en")))
        && text(h.get("text").and_then(|t| t.get("de")))
}

fn bad_commands(file: &str) -> Vec<String> {
    let doc: Value = serde_json::from_str(file).expect("commands.json is JSON");
    let list = doc["commands"].as_array().expect("commands is a list");
    assert!(!list.is_empty(), "no commands");
    list.iter()
        .filter(|c| !help_is_valid(c))
        .map(|c| c["capability"].as_str().unwrap_or("?").to_owned())
        .collect()
}

#[test]
fn every_shipped_command_has_a_help_the_starter_reads() {
    let bad = bad_commands(COMMANDS);
    assert!(
        bad.is_empty(),
        "commands with a bad help (command-help refusal): {bad:?}"
    );
}

#[test]
fn the_embedded_copy_is_the_shipped_file() {
    assert_eq!(
        EMBEDDED, COMMANDS,
        "data/commands.json differs from catalog/commands.json: copy the file"
    );
}

#[test]
fn a_missing_german_text_is_found() {
    let one = r#"{"commands":[{"capability":"x.y","help":{"topic":"x-y","text":{"en":"a"}}}]}"#;
    assert_eq!(bad_commands(one), vec!["x.y".to_owned()]);
}
