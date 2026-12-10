//! The public surface of the crate keeps no way to build an `Asker` (the object that says who asks and whether the facts port
//! named her a human) and exposes no write function that takes one.
//!
//! Pattern: Architecture test (a source-level check; a compile-fail test is more than this needs). It reads `src/lib.rs` and
//! `src/asker.rs`: the modules that hold the writes are `pub(crate)`, the re-exports are the provider and the store only, and the
//! asker has private fields and its only constructor is `pub(crate)`.

use std::fs;
use std::path::Path;

fn source(name: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name)).unwrap()
}

/// Modules that decide who may do what or write rows: never `pub`.
const HIDDEN: [&str; 29] = [
    "asker",
    "ops_group",
    "ops_member",
    "ops_member_check",
    "ops_nest",
    "ops_nest_request",
    "ops_trash",
    "nest_load",
    "nest_write",
    "provider_nest",
    "query_nest",
    "pending",
    "edge_mode",
    "standing",
    "ops_right",
    "query_right",
    "query_log",
    "history",
    "holding",
    "restore_edges",
    "provider_rights",
    "invitation_status",
    "invite_write",
    "ops_invite",
    "ops_invite_answer",
    "provider_invite",
    "query_invite",
    "rows_invitation",
    "visibility",
];

#[test]
fn the_modules_that_write_or_decide_are_not_public() {
    let lib = source("lib.rs");
    for m in HIDDEN {
        assert!(
            !lib.contains(&format!("pub mod {m};")),
            "`{m}` must be pub(crate)"
        );
        assert!(
            lib.contains(&format!("pub(crate) mod {m};")),
            "`{m}` is not declared"
        );
    }
}

#[test]
fn only_the_provider_and_the_store_are_re_exported() {
    let lib = source("lib.rs");
    let exports: Vec<&str> = lib
        .lines()
        .filter(|l| l.starts_with("pub use "))
        .map(str::trim)
        .collect();
    assert_eq!(
        exports,
        [
            "pub use provider::{Clock, LocalGroups};",
            "pub use store::Store;"
        ]
    );
}

#[test]
fn an_asker_cannot_be_built_from_outside() {
    let s = source("asker.rs");
    assert!(
        s.contains("pub(crate) struct Asker"),
        "the type is crate-private"
    );
    assert!(
        !s.lines().any(|l| l.trim_start().starts_with("pub human")
            || l.trim_start().starts_with("pub actor")
            || l.trim_start().starts_with("pub now")
            || l.trim_start().starts_with("pub limit")),
        "a public field would let a caller build an Asker by hand"
    );
    assert!(s.contains("pub(crate) fn new("), "the one constructor");
    let made: Vec<_> = fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("src"))
        .unwrap()
        .flatten()
        .filter(|e| {
            fs::read_to_string(e.path())
                .is_ok_and(|t| t.contains("Asker::new(") && !t.contains("pub(crate) fn new("))
        })
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(made, ["provider_nest.rs"], "only the door makes an asker");
}

/// Every `pub` line of a source file that opens a function or type (the `pub(crate)` ones do not match).
fn pub_items(name: &str) -> Vec<String> {
    source(name)
        .lines()
        .map(str::trim)
        .filter(|l| {
            l.starts_with("pub fn ")
                || l.starts_with("pub async fn ")
                || l.starts_with("pub const fn ")
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_store_has_no_public_way_to_read_or_write_rows() {
    // Anything that can run SQL or open a unit of work past the asker, the rights and the facts gate is crate-private.
    let store = pub_items("store.rs");
    assert_eq!(
        store.len(),
        1,
        "only `Store::open` is public, found {store:?}"
    );
    assert!(store[0].starts_with("pub async fn open("), "{store:?}");
    let s = source("store.rs");
    assert!(s.contains("pub(crate) async fn begin("));
    assert!(s.contains("pub(crate) async fn read("));
}

#[test]
fn the_unit_of_work_has_no_public_function() {
    let tx = pub_items("tx.rs");
    assert!(tx.is_empty(), "the whole Tx API is pub(crate): {tx:?}");
    let t = source("tx.rs");
    for f in [
        "inner",
        "query",
        "exec",
        "insert",
        "upsert",
        "finish",
        "finish_kept",
    ] {
        assert!(
            t.lines().any(|l| {
                let l = l.trim_start();
                l.starts_with("pub(crate)") && l.contains(&format!("fn {f}("))
                    || l.starts_with("pub(crate)") && l.contains(&format!("fn {f}<"))
            }),
            "`{f}` must be pub(crate)"
        );
    }
    assert!(
        source("lib.rs").contains("pub(crate) mod tx;"),
        "the module of the unit of work stays crate-private"
    );
}
