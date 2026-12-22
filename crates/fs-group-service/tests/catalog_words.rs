//! The words of the module: one entry in each language per label of the type catalog and of `catalog/commands.json`, nothing left
//! over, none empty.
//!
//! Pattern: Contract test – the files `texts/*.mf2` are the words, `catalog/commands.json` and the type catalog the labels.

use std::collections::BTreeSet;

use fs_group_service::{
    EffectiveMemberType, GroupType, InvitationType, MembershipType, NestingRequestType, NestingType,
};
use fs_kernel_types::DescribesType as _;
use serde_json::Value;

const EN: &str = include_str!("../../../texts/en.mf2");
const DE: &str = include_str!("../../../texts/de.mf2");
const COMMANDS: &str = include_str!("../../../catalog/commands.json");

fn commands() -> Vec<Value> {
    serde_json::from_str::<Value>(COMMANDS).unwrap()["commands"]
        .as_array()
        .unwrap()
        .clone()
}

/// The words the kind sheet says: the label of a hosted kind and the reason of a function it declares absent.
fn sheet_labels(into: &mut BTreeSet<String>) {
    let sheet = serde_json::from_str::<Value>(COMMANDS).unwrap();
    for kind in sheet["kinds"].as_array().unwrap() {
        into.extend(kind["label"].as_str().map(str::to_owned));
        for absent in kind["absent"].as_array().into_iter().flatten() {
            into.extend(absent["reason"].as_str().map(str::to_owned));
        }
    }
}

fn ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id.to_owned()))
        .collect()
}

fn type_labels(d: fs_kernel_types::TypeDescription, labels: &mut BTreeSet<String>) {
    labels.insert(d.label.clone());
    for f in d.fields {
        labels.extend(f.choices.iter().map(|c| format!("{}.{c}", f.label)));
        labels.insert(f.label);
    }
}

fn command_labels(c: &Value, labels: &mut BTreeSet<String>) {
    labels.extend(c["label"].as_str().map(str::to_owned));
    labels.extend(c["question"].as_str().map(str::to_owned));
    for p in c["params"].as_array().unwrap() {
        for key in ["group", "hint", "label"] {
            labels.extend(p[key].as_str().map(str::to_owned));
        }
        for ch in p["choices"].as_array().into_iter().flatten() {
            labels.insert(ch["label"].as_str().unwrap().to_owned());
        }
    }
}

#[test]
fn the_words_pair_up_and_cover_exactly_the_labels() {
    // The packer wants every word in every language; the German words of the nestings and invitations are English placeholders
    // for now (a card), so this test cannot tell them apart and does not try to.
    let mut labels = BTreeSet::new();
    for d in [
        GroupType::describe(),
        MembershipType::describe(),
        NestingType::describe(),
        NestingRequestType::describe(),
        InvitationType::describe(),
        EffectiveMemberType::describe(),
    ] {
        type_labels(d, &mut labels);
    }
    for c in commands() {
        command_labels(&c, &mut labels);
    }
    sheet_labels(&mut labels);
    for (language, text) in [("en", EN), ("de", DE)] {
        let words = ids(text);
        assert_eq!(
            labels.difference(&words).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: missing"
        );
        assert_eq!(
            words.difference(&labels).collect::<Vec<_>>(),
            Vec::<&String>::new(),
            "{language}: left over"
        );
        let empty: Vec<_> = text
            .lines()
            .filter(|l| !l.starts_with(['#', ' ', '\t']) && !l.trim().is_empty())
            .filter_map(|l| l.split_once(" = "))
            .filter(|(_, word)| word.trim().is_empty())
            .map(|(id, _)| id)
            .collect();
        assert!(empty.is_empty(), "{language}: empty text for {empty:?}");
    }
}
