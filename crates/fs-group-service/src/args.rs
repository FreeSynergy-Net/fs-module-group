//! The text arguments of the read commands, and the ids, limits and filters they name.
//!
//! Pattern: Builder (small checks) – every value is text; nothing is taken that is not allowed, nothing twice; an invalid value is
//! a refusal with its field and its reason. The record ids are `urn:uuid:` references, as the contract writes them.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::MemberFilter;
use fs_kernel_group_directory::groups::shared::{BasicValue as _, ObjectId, Reference};
use fs_kernel_group_directory::{id_of_reference, reference_of};
use fs_kernel_interfaces::module::{Invocation, Refusal, Value};

use crate::forms::{PAGE_MAX, refuse};

/// The arguments `group.get` takes: the group (`id`, or the record).
pub const GET_ARGS: [&str; 1] = ["id"];
/// The arguments `group.list` takes: the trash filter and paging.
pub const LIST_ARGS: [&str; 3] = ["trash", "cursor", "limit"];
/// The arguments `group.search` takes: the text (required) and the same as `group.list`.
pub const SEARCH_ARGS: [&str; 4] = ["text", "trash", "cursor", "limit"];
/// The arguments `group.member.list` takes: the group, which members, paging.
pub const MEMBER_LIST_ARGS: [&str; 4] = ["group", "filter", "cursor", "limit"];

pub(crate) fn bad(field: &str, why: impl std::fmt::Display) -> Refusal {
    refuse("bad-arguments", 400, format!("{field}: {why}"))
}

/// The text values by path; a path that is not in `allowed` or that comes twice is refused with the reason, never dropped.
pub(crate) fn collect(
    args: &[Value],
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, Refusal> {
    let mut got = BTreeMap::new();
    for a in args {
        if !allowed.contains(&a.path.as_str()) {
            return Err(bad(
                &a.path,
                format!("unknown argument (allowed: {})", allowed.join(", ")),
            ));
        }
        if got.insert(a.path.clone(), a.text.clone()).is_some() {
            return Err(bad(&a.path, "given twice"));
        }
    }
    Ok(got)
}

/// The id a record id or a bare uuid names (`urn:uuid:...`); anything else is `None`.
pub(crate) fn id_of(text: &str) -> Option<ObjectId> {
    let text = text.trim();
    let full = if text.starts_with("urn:") {
        text.to_owned()
    } else {
        format!("urn:uuid:{text}")
    };
    Reference::parse(&full)
        .ok()
        .and_then(|r| id_of_reference(&r))
}

/// The record id of a group or a membership: `urn:uuid:<uuid>`.
#[must_use]
pub fn record_id(id: ObjectId) -> String {
    reference_of(id).canonical()
}

/// The group `record` or the argument `id` names (the same one); none is `None`.
///
/// # Errors
/// Both name different groups, or one is no id.
pub fn target(c: &Invocation, id: Option<&String>) -> Result<Option<ObjectId>, Refusal> {
    let of = |t: &str| {
        id_of(t).ok_or_else(|| {
            refuse(
                "unknown-record",
                404,
                format!("no group {t:?} (an id is urn:uuid:...)"),
            )
        })
    };
    let given = |t: Option<&str>| t.filter(|t| !t.is_empty()).map(of).transpose();
    match (given(c.record.as_deref())?, given(id.map(String::as_str))?) {
        (Some(r), Some(a)) if r != a => Err(bad("id", "`record` and `id` name different groups")),
        (r, a) => Ok(r.or(a)),
    }
}

/// The page size a text names (1 to `PAGE_MAX`; none = `PAGE_MAX`).
pub(crate) fn limit_of(l: Option<&String>) -> Result<u32, Refusal> {
    match l.map(|l| l.trim()) {
        None | Some("") => Ok(PAGE_MAX),
        Some(l) => l
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=PAGE_MAX).contains(n))
            .ok_or_else(|| bad("limit", format!("is a number from 1 to {PAGE_MAX}"))),
    }
}

/// The trash filter a text names: `exclude` (the default), `include`, `only`; the same words as `event.list`. Returns the two
/// switches of the contract: `include_deleted`, and `only` (the rest is cut away by the caller; the contract has no "only").
pub(crate) fn trash_of(t: Option<&str>) -> Result<(bool, bool), Refusal> {
    match t.map(str::trim) {
        None | Some("" | "exclude") => Ok((false, false)),
        Some("include") => Ok((true, false)),
        Some("only") => Ok((true, true)),
        Some(_) => Err(bad("trash", "is exclude, include or only")),
    }
}

/// The member filter a text names: `current` (the default), `former`, `all`.
pub(crate) fn filter_of(t: Option<&str>) -> Result<MemberFilter, Refusal> {
    match t.map(str::trim) {
        None | Some("" | "current") => Ok(MemberFilter::Current),
        Some("former") => Ok(MemberFilter::Former),
        Some("all") => Ok(MemberFilter::All),
        Some(_) => Err(bad("filter", "is current, former or all")),
    }
}
