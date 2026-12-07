//! The read commands on the groups: `group.get`, `group.list`, `group.search`.
//!
//! Pattern: Command (one handler object per command, `handler.rs`) over the trait `GroupRecords`; the filter and the answer as in
//! `reads.rs`.
//! TEMPORARY: these three handlers stay ONLY until OM-4 is landed (the generic core serves `get`, `list` and `search` once for all
//! modules, `records.read`); then this file goes. Do not copy them into another module.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_group_directory::groups::{GroupMemberships, GroupRecords};
use fs_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::Keyed;

use crate::args::{GET_ARGS, LIST_ARGS, SEARCH_ARGS, bad, collect, limit_of, record_id, target};
use crate::core::GroupCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{COMMAND_GET, COMMAND_LIST, COMMAND_SEARCH, refuse};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::reads::{GroupReading, counted};

/// `group.get`: the group exists and may be read; the answer is its record (the whole record is `page` of `single-record`
/// with the id as scope). Only until OM-4.
pub(crate) struct Get;

impl Keyed for Get {
    fn key(&self) -> &str {
        COMMAND_GET
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Get {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &GET_ARGS)?;
            no_expect(c)?;
            let id = target(c, got.get("id"))?
                .ok_or_else(|| refuse("bad-arguments", 400, "id: is missing (or the record)"))?;
            let found = unit.provider.get(id).await.map_err(|e| refusal_of(&e))?;
            let found = found.ok_or_else(|| refuse("unknown-record", 404, "no such group"))?;
            let mut done = Applied::default();
            done.record = record_id(found.id);
            "group-found".clone_into(&mut done.text);
            Ok(done)
        })
    }
}

/// `group.list`: a page of the groups by trash filter. Only until OM-4.
pub(crate) struct List;

impl Keyed for List {
    fn key(&self) -> &str {
        COMMAND_LIST
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for List {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &LIST_ARGS)?;
            let reading = GroupReading {
                text: None,
                trash: got.get("trash").cloned(),
            };
            read_groups(&*unit.provider, c, &got, reading, "group-list").await
        })
    }
}

/// `group.search`: a page of the groups whose name or kind holds the text, by trash filter. Only until OM-4.
pub(crate) struct Search;

impl Keyed for Search {
    fn key(&self) -> &str {
        COMMAND_SEARCH
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Search {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &SEARCH_ARGS)?;
            let text = got.get("text").map(|t| t.trim().to_owned());
            if text.as_deref().is_none_or(str::is_empty) {
                return Err(bad("text", "is missing or empty"));
            }
            let reading = GroupReading {
                text,
                trash: got.get("trash").cloned(),
            };
            read_groups(&*unit.provider, c, &got, reading, "group-search").await
        })
    }
}

async fn read_groups<G: GroupRecords + GroupMemberships + 'static>(
    provider: &G,
    c: &Invocation,
    got: &BTreeMap<String, String>,
    reading: GroupReading,
    word: &str,
) -> Result<Applied, Refusal> {
    no_expect(c)?;
    let limit = limit_of(got.get("limit"))? as usize;
    let cursor = got.get("cursor").map_or("", String::as_str);
    let (items, next) = GroupCore::group_rows(provider, &reading, cursor, limit).await?;
    let mut done = Applied::default();
    done.record = reading.scope();
    done.text = counted(word, items.len(), next.is_some());
    Ok(done)
}
