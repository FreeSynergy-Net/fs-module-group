//! A history entry as the typed changes of the layer's log: `HistoryKind` to fields and back, the ONE place that knows the words.
//!
//! Pattern: Data Mapper (the contract's closed `HistoryKind` is written as a `what` word and its payload fields, one `activity`
//! row per entry; reading a row gives the same `HistoryKind`). An edge entry also carries `child` and `parent`, so the change
//! stream can tell which group is the child. The two `match` blocks stand over the closed contract enum in exactly this file.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{Error, HistoryKind, Result, RoleRef, StorageKind};
use fs_objects::v5::log::{FieldChange, Kind};
use fs_objects::v5::log_codec::LogValue;

use crate::grants::{of_word as right_of, word as right_word};
use crate::history_words::{field_of, field_word, invitation_of, invitation_word};
use crate::nest_write::Pair;
use crate::{codec, pending, roles};

fn put(field: &str, v: LogValue) -> FieldChange {
    FieldChange {
        field: field.to_owned(),
        row_key: None,
        old: None,
        new: Some(v),
    }
}

fn word(w: &str) -> FieldChange {
    put("what", LogValue::Text(w.to_owned()))
}

fn role_field(name: &str, r: Option<&RoleRef>) -> Option<FieldChange> {
    roles::text_of(r).map(|t| put(name, LogValue::Text(t)))
}

/// The layer's activity kind and the changes of an entry.
// One `match` over the closed contract enum, in exactly this place (a split would only spread the same distinction).
#[allow(clippy::too_many_lines)]
#[must_use]
pub fn encode(kind: &HistoryKind, edge: Option<Pair>) -> (Kind, Vec<FieldChange>) {
    let object = |n: &str, id: ObjectId| put(n, LogValue::Object(id));
    let person = |n: &str, p: &PersonRef| put(n, LogValue::Person(p.clone()));
    let mode = |n: &str, m| put(n, LogValue::Text(codec::mode_word(m).to_owned()));
    let (k, what, mut fields): (Kind, &str, Vec<FieldChange>) = match kind {
        HistoryKind::Created => (Kind::Create, "created", vec![]),
        HistoryKind::Updated { fields } => (
            Kind::Update,
            "updated",
            vec![put(
                "fields",
                LogValue::Text(
                    fields
                        .iter()
                        .map(|f| field_word(*f))
                        .collect::<Vec<_>>()
                        .join(","),
                ),
            )],
        ),
        HistoryKind::Deleted => (Kind::Delete, "deleted", vec![]),
        HistoryKind::Restored => (Kind::Undo, "restored", vec![]),
        HistoryKind::NestingLinked { other, mode: m } => (
            Kind::Add,
            "nesting_linked",
            vec![object("other", *other), mode("mode", *m)],
        ),
        HistoryKind::NestingRequested { other, mode: m } => (
            Kind::Invite,
            "nesting_requested",
            vec![object("other", *other), mode("mode", *m)],
        ),
        HistoryKind::NestingAnswered { other, state } => (
            Kind::Update,
            "nesting_answered",
            vec![
                object("other", *other),
                put(
                    "state",
                    LogValue::Text(pending::of(*state).word().to_owned()),
                ),
            ],
        ),
        HistoryKind::NestingModeChanged { other, from, to } => (
            Kind::Update,
            "nesting_mode_changed",
            vec![
                object("other", *other),
                mode("from", *from),
                mode("to", *to),
            ],
        ),
        HistoryKind::NestingRemoved { other } => (
            Kind::Remove,
            "nesting_removed",
            vec![object("other", *other)],
        ),
        HistoryKind::MemberAdded { person: p, role } => (
            Kind::Add,
            "member_added",
            [Some(person("person", p)), role_field("role", role.as_ref())]
                .into_iter()
                .flatten()
                .collect(),
        ),
        HistoryKind::RoleChanged {
            person: p,
            from,
            to,
        } => (
            Kind::Update,
            "role_changed",
            [
                Some(person("person", p)),
                role_field("from", from.as_ref()),
                role_field("to", to.as_ref()),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        HistoryKind::MemberRemoved { person: p } => {
            (Kind::Remove, "member_removed", vec![person("person", p)])
        }
        HistoryKind::Invited { invitee } => {
            (Kind::Invite, "invited", vec![person("person", invitee)])
        }
        HistoryKind::InvitationClosed { invitee, state } => (
            Kind::Update,
            "invitation_closed",
            vec![
                person("person", invitee),
                put("state", LogValue::Text(invitation_word(*state).to_owned())),
            ],
        ),
        HistoryKind::Granted { holder, right } => (
            Kind::Add,
            "granted",
            vec![
                person("person", holder),
                put("right", LogValue::Text(right_word(*right).to_owned())),
            ],
        ),
        HistoryKind::GrantRevoked { holder, right } => (
            Kind::Remove,
            "grant_revoked",
            vec![
                person("person", holder),
                put("right", LogValue::Text(right_word(*right).to_owned())),
            ],
        ),
    };
    let mut out = vec![word(what)];
    out.append(&mut fields);
    if let Some(p) = edge {
        out.push(object("child", p.child));
        out.push(object("parent", p.parent));
    }
    (k, out)
}

/// What the changes of one entry hold, by field name.
struct Fields<'a>(&'a [FieldChange]);

impl Fields<'_> {
    fn get(&self, name: &str) -> Option<&LogValue> {
        self.0
            .iter()
            .find(|f| f.field == name)
            .and_then(|f| f.new.as_ref())
    }
    fn text(&self, name: &str) -> Result<String> {
        match self.get(name) {
            Some(LogValue::Text(t)) => Ok(t.clone()),
            _ => Err(corrupt()),
        }
    }
    fn object(&self, name: &str) -> Result<ObjectId> {
        match self.get(name) {
            Some(LogValue::Object(o)) => Ok(*o),
            _ => Err(corrupt()),
        }
    }
    fn person(&self, name: &str) -> Result<PersonRef> {
        match self.get(name) {
            Some(LogValue::Person(p)) => Ok(p.clone()),
            _ => Err(corrupt()),
        }
    }
    fn role(&self, name: &str) -> Result<Option<RoleRef>> {
        roles::of_text(match self.get(name) {
            Some(LogValue::Text(t)) => Some(t.clone()),
            _ => None,
        })
    }
    fn mode(&self, name: &str) -> Result<fs_kernel_group_directory::groups::NestingMode> {
        codec::mode_of(&self.text(name)?)
    }
}

fn corrupt() -> Error {
    Error::Storage(StorageKind::Corrupt)
}

/// The entry the changes of one activity row stand for, and the two groups of an edge entry.
///
/// # Errors
/// `Storage(Corrupt)` for a row that is no entry of this module.
pub fn decode(changes: &[FieldChange]) -> Result<(HistoryKind, Option<Pair>)> {
    let f = Fields(changes);
    let edge = match (f.object("child"), f.object("parent")) {
        (Ok(child), Ok(parent)) => Some(Pair { child, parent }),
        _ => None,
    };
    let kind = match f.text("what")?.as_str() {
        "created" => HistoryKind::Created,
        "updated" => HistoryKind::Updated {
            fields: f
                .text("fields")?
                .split(',')
                .filter(|w| !w.is_empty())
                .map(field_of)
                .collect::<Result<_>>()?,
        },
        "deleted" => HistoryKind::Deleted,
        "restored" => HistoryKind::Restored,
        "nesting_linked" => HistoryKind::NestingLinked {
            other: f.object("other")?,
            mode: f.mode("mode")?,
        },
        "nesting_requested" => HistoryKind::NestingRequested {
            other: f.object("other")?,
            mode: f.mode("mode")?,
        },
        "nesting_answered" => HistoryKind::NestingAnswered {
            other: f.object("other")?,
            state: pending::of_word(&f.text("state")?)?.state(),
        },
        "nesting_mode_changed" => HistoryKind::NestingModeChanged {
            other: f.object("other")?,
            from: f.mode("from")?,
            to: f.mode("to")?,
        },
        "nesting_removed" => HistoryKind::NestingRemoved {
            other: f.object("other")?,
        },
        "member_added" => HistoryKind::MemberAdded {
            person: f.person("person")?,
            role: f.role("role")?,
        },
        "role_changed" => HistoryKind::RoleChanged {
            person: f.person("person")?,
            from: f.role("from")?,
            to: f.role("to")?,
        },
        "member_removed" => HistoryKind::MemberRemoved {
            person: f.person("person")?,
        },
        "invited" => HistoryKind::Invited {
            invitee: f.person("person")?,
        },
        "invitation_closed" => HistoryKind::InvitationClosed {
            invitee: f.person("person")?,
            state: invitation_of(&f.text("state")?)?,
        },
        "granted" => HistoryKind::Granted {
            holder: f.person("person")?,
            right: right_of(&f.text("right")?)?,
        },
        "grant_revoked" => HistoryKind::GrantRevoked {
            holder: f.person("person")?,
            right: right_of(&f.text("right")?)?,
        },
        _ => return Err(corrupt()),
    };
    Ok((kind, edge))
}
