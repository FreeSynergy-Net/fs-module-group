//! The records of the module: a group or a membership as a record of the form `rows` or `single-record`.
//!
//! Pattern: Adapter (Projection) – the groups and memberships of the contract as `RecordView`s by the field names of
//! `catalog/forms.json`. A display name of a person is read when the row is made and never stored; a time is RFC 3339 (UTC).

use fs_group::roles::role_member;
use fs_kernel_group_directory::groups::shared::{BasicValue as _, PersonRef, Utc};
use fs_kernel_group_directory::groups::{
    Group, GroupSummary, Membership, RoleRef, role_manager, role_owner,
};
use fs_kernel_interfaces::module::{RecordView, Value};

use crate::args::record_id;

/// The word `state` of a group in the trash.
pub const STATE_TRASH: &str = "trash";

/// A time as RFC 3339 (UTC); the milliseconds as a number where it has no calendar form.
pub(crate) fn rfc(t: Utc) -> String {
    t.to_rfc3339().unwrap_or_else(|| t.millis().to_string())
}

pub(crate) fn value(path: &str, text: impl AsRef<str>) -> Value {
    Value::new(path, text.as_ref())
}

/// A row of the groups: `name`, `kind`, `members` (direct, current; left out where the asker may not see them) and `state` (the trash).
#[must_use]
pub fn group_row(g: &GroupSummary) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(g.id);
    view.values.push(value("name", &g.name));
    if let Some(kind) = &g.kind {
        view.values.push(value("kind", kind));
    }
    if let Some(n) = g.direct_members {
        view.values.push(value("members", n.to_string()));
    }
    if g.restorable_until.is_some() {
        view.values.push(value("state", STATE_TRASH));
    }
    view
}

/// The single record of a group: the values a dialog starts with (`name`, `kind`, `description`, `created`, `members`).
#[must_use]
pub fn group_whole(g: &Group, members: Option<u32>) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(g.id);
    view.values.push(value("name", &g.name));
    if let Some(kind) = &g.kind {
        view.values.push(value("kind", kind));
    }
    if let Some(text) = &g.description {
        view.values.push(value("description", text));
    }
    view.values.push(value("created", rfc(g.created)));
    if let Some(n) = members {
        view.values.push(value("members", n.to_string()));
    }
    view
}

/// The word of a role: `owner`, `manager`, `member` (no role), or the reference of another role.
#[must_use]
pub fn role_word(role: Option<&RoleRef>) -> String {
    match role {
        None => "member".to_owned(),
        Some(r) if *r == role_owner() => "owner".to_owned(),
        Some(r) if *r == role_manager() => "manager".to_owned(),
        Some(r) if *r == role_member() => "member".to_owned(),
        Some(r) => r.0.canonical(),
    }
}

/// A row of the members: `person` (the display name, or the reference where the person module does not say), `who` (the
/// reference), `role`, `since`, `until` (only for a former member).
#[must_use]
pub fn member_row(m: &Membership, shown: Option<&str>) -> RecordView {
    let who: &PersonRef = &m.person;
    let mut view = RecordView::default();
    view.id = record_id(m.id);
    view.values
        .push(value("person", shown.unwrap_or(&who.id.canonical())));
    view.values.push(value("who", who.id.canonical()));
    view.values.push(value("role", role_word(m.role.as_ref())));
    view.values.push(value("since", rfc(m.since)));
    if let Some(until) = m.until {
        view.values.push(value("until", rfc(until)));
    }
    view
}
