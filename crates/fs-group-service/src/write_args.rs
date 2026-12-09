//! The text arguments of the write commands, and the groups, people and roles they name.
//!
//! Pattern: Builder (small checks) – every value is text; the fields a command is given become the draft or the patch of the
//! contract (`GroupDraft`, `GroupPatch`) and nothing else (no colour, no mirror: the contract has none in stage 1). A group is named by
//! its id or, where that is no id, by its exact name (case ignored); a name that fits two groups is refused, never guessed.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_group_directory::groups::shared::{
    BasicValue as _, ObjectId, PersonArt, PersonRef, Reference,
};
use fs_group_directory::groups::{
    GroupDraft, GroupPatch, GroupQuery, GroupRecords, NestingMode, ParentFilter, RoleRef,
    Visibility, role_manager,
};
use fs_interfaces::module::{Context, Refusal};

use crate::args::{bad, id_of};
use crate::errors::refusal_of;
use crate::forms::{PAGE_MAX, refuse};

/// The arguments `group.create` takes.
pub const CREATE_ARGS: [&str; 6] = [
    "name",
    "kind",
    "description",
    "sensitive",
    "visibility",
    "mode",
];
/// The arguments `group.update` takes: the group (`id`, or the record) and the fields to change.
pub const UPDATE_ARGS: [&str; 7] = [
    "id",
    "name",
    "kind",
    "description",
    "sensitive",
    "visibility",
    "mode",
];
/// The arguments `group.delete` takes: the group.
pub const DELETE_ARGS: [&str; 1] = ["id"];
/// The arguments `group.restore` takes: the group.
pub const RESTORE_ARGS: [&str; 1] = ["id"];
/// The arguments `group.member.add` takes: the group, the person, the role.
pub const MEMBER_ADD_ARGS: [&str; 3] = ["group", "person", "role"];
/// The arguments `group.member.role` takes: the membership (and, to find it faster, its group), the role.
pub const MEMBER_ROLE_ARGS: [&str; 3] = ["membership", "group", "role"];
/// The arguments `group.member.remove` takes: the membership (and, to find it faster, its group).
pub const MEMBER_REMOVE_ARGS: [&str; 2] = ["membership", "group"];

/// The fields of a group a call names; what it does not name stays `None`.
#[derive(Debug, Default)]
pub(crate) struct Fields {
    name: Option<String>,
    kind: Option<String>,
    description: Option<String>,
    sensitive: Option<bool>,
    visibility: Option<Visibility>,
    mode: Option<NestingMode>,
}

fn given<'a>(got: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    got.get(key).map(String::as_str)
}

fn flag(text: &str) -> Result<bool, Refusal> {
    match text.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(bad("sensitive", "is true or false")),
    }
}

fn visibility(text: &str) -> Result<Visibility, Refusal> {
    match text.trim() {
        "everyone" => Ok(Visibility::Everyone),
        "members" => Ok(Visibility::Members),
        "managers" => Ok(Visibility::Managers),
        _ => Err(bad("visibility", "is everyone, members or managers")),
    }
}

fn mode(text: &str) -> Result<NestingMode, Refusal> {
    match text.trim() {
        "bottom_up" => Ok(NestingMode::BottomUp),
        "top_down" => Ok(NestingMode::TopDown),
        "single" => Ok(NestingMode::Single),
        _ => Err(bad("mode", "is bottom_up, top_down or single")),
    }
}

impl Fields {
    /// The fields in `got`; a value that is no word of its field is refused with the field.
    pub fn of(got: &BTreeMap<String, String>) -> Result<Self, Refusal> {
        Ok(Self {
            name: given(got, "name").map(|n| n.trim().to_owned()),
            kind: given(got, "kind").map(|k| k.trim().to_owned()),
            description: given(got, "description").map(|d| d.trim().to_owned()),
            sensitive: given(got, "sensitive").map(flag).transpose()?,
            visibility: given(got, "visibility").map(visibility).transpose()?,
            mode: given(got, "mode").map(mode).transpose()?,
        })
    }

    /// The draft of a new group: the name is required; members only see it, bottom-up, until the call says otherwise.
    pub fn draft(self) -> Result<GroupDraft, Refusal> {
        let name = self
            .name
            .filter(|n| !n.is_empty())
            .ok_or_else(|| bad("name", "is missing or empty"))?;
        Ok(GroupDraft {
            name,
            kind: self.kind.filter(|k| !k.is_empty()),
            description: self.description.filter(|d| !d.is_empty()),
            default_mode: self.mode.unwrap_or(NestingMode::BottomUp),
            visibility: self.visibility.unwrap_or(Visibility::Members),
            sensitive: self.sensitive.unwrap_or(false),
            mirror: false,
        })
    }

    /// The patch: only what is given; an empty kind or description takes it away, an empty name is refused.
    pub fn patch(self) -> Result<GroupPatch, Refusal> {
        if self.name.as_deref() == Some("") {
            return Err(bad("name", "cannot be empty"));
        }
        let patch = GroupPatch {
            name: self.name,
            kind: self.kind.map(|k| (!k.is_empty()).then_some(k)),
            description: self.description.map(|d| (!d.is_empty()).then_some(d)),
            default_mode: self.mode,
            visibility: self.visibility,
            sensitive: self.sensitive,
            mirror: None,
        };
        if patch == GroupPatch::default() {
            return Err(bad("name", "at least one field to change is needed"));
        }
        Ok(patch)
    }
}

/// The role a word names: `member` (no special role) or `manager`; the owner is never given away by a call.
pub(crate) fn role_of(word: Option<&str>) -> Result<Option<RoleRef>, Refusal> {
    match word.map(str::trim) {
        None | Some("" | "member") => Ok(None),
        Some("manager") => Ok(Some(role_manager())),
        Some("owner") => Err(refuse(
            "forbidden",
            403,
            "the owner of a group is never given by a call",
        )),
        Some(_) => Err(bad("role", "is member or manager")),
    }
}

/// The person a text names: `me` (the person of this request) or her reference (`urn:uuid:..`, a profile of the person module).
///
/// The parameter `person` IS declared as a `reference` to a Person (field `who`), so a host can offer a picker; only the wire value is still text.
pub(crate) fn person_of(cx: &Context, text: Option<&str>) -> Result<PersonRef, Refusal> {
    let text = text
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| bad("person", "is missing"))?;
    if text == "me" {
        return Ok(cx.person().clone());
    }
    let id = Reference::parse(text).map_err(|_| {
        bad(
            "person",
            "is `me` or the reference of a person (urn:uuid:...)",
        )
    })?;
    if id == cx.person().id {
        return Ok(cx.person().clone());
    }
    Ok(PersonRef {
        id,
        art: PersonArt::Profile,
        abzug: None,
    })
}

/// The id of the group `text` names: an id, or else the exact name (case ignored) of one group; `trash` looks in the trash only.
async fn one<G: GroupRecords>(provider: &G, text: &str, trash: bool) -> Result<ObjectId, Refusal> {
    if let Some(id) = id_of(text) {
        return Ok(id);
    }
    let query = GroupQuery {
        text: text.trim().to_owned(),
        parent: ParentFilter::Any,
        member: None,
        include_deleted: trash,
    };
    let page = provider
        .list(&query, None, PAGE_MAX as usize)
        .await
        .map_err(|e| refusal_of(&e))?;
    let want = text.trim().to_lowercase();
    let hits: Vec<_> = page
        .items
        .iter()
        .filter(|g| g.name.trim().to_lowercase() == want && g.restorable_until.is_some() == trash)
        .collect();
    match hits.as_slice() {
        [one] => Ok(one.id),
        [] => Err(refuse("unknown-record", 404, format!("no group {text:?}"))),
        many => Err(refuse(
            "conflict",
            409,
            format!("{} groups are called {text:?}: name her by id", many.len()),
        )),
    }
}

/// The group `record` or the argument `arg` names (the same one); none named is `None`.
pub(crate) async fn group_of<G: GroupRecords>(
    provider: &G,
    record: Option<&str>,
    arg: Option<&String>,
    trash: bool,
) -> Result<Option<ObjectId>, Refusal> {
    fn named(t: Option<&str>) -> Option<&str> {
        t.map(str::trim).filter(|t| !t.is_empty())
    }
    let first = match named(record) {
        Some(t) => Some(one(provider, t, trash).await?),
        None => None,
    };
    let second = match named(arg.map(String::as_str)) {
        Some(t) => Some(one(provider, t, trash).await?),
        None => None,
    };
    match (first, second) {
        (Some(a), Some(b)) if a != b => Err(bad("id", "`record` and `id` name different groups")),
        (a, b) => Ok(a.or(b)),
    }
}

/// `group_of`, but the group must be named.
pub(crate) async fn group_needed<G: GroupRecords>(
    provider: &G,
    record: Option<&str>,
    arg: Option<&String>,
    field: &str,
    trash: bool,
) -> Result<ObjectId, Refusal> {
    group_of(provider, record, arg, trash)
        .await?
        .ok_or_else(|| bad(field, "is missing (or the record)"))
}
