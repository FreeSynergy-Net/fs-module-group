//! The stored words of the small closed contract enums the log writes: a changed field of a group and the state of an invitation.
//!
//! Pattern: Registry (one table per enum, the stored word and its value side by side; each enum is mapped in exactly this place).

use fs_kernel_group_directory::groups::{Error, GroupField, InvitationState, Result, StorageKind};

const FIELDS: [(GroupField, &str); 8] = [
    (GroupField::Name, "name"),
    (GroupField::Kind, "kind"),
    (GroupField::Description, "description"),
    (GroupField::DefaultMode, "default_mode"),
    (GroupField::Visibility, "visibility"),
    (GroupField::Sensitive, "sensitive"),
    (GroupField::Ai, "ai"),
    (GroupField::Mirror, "mirror"),
];

const INVITATIONS: [(InvitationState, &str); 5] = [
    (InvitationState::Pending, "pending"),
    (InvitationState::Accepted, "accepted"),
    (InvitationState::Declined, "declined"),
    (InvitationState::Revoked, "revoked"),
    (InvitationState::Expired, "expired"),
];

fn word_of<T: Copy + PartialEq>(table: &[(T, &'static str)], v: T) -> &'static str {
    table.iter().find(|(x, _)| *x == v).map_or("", |(_, w)| w)
}

fn value_of<T: Copy>(table: &[(T, &'static str)], w: &str) -> Result<T> {
    table
        .iter()
        .find(|(_, x)| *x == w)
        .map(|(v, _)| *v)
        .ok_or(Error::Storage(StorageKind::Corrupt))
}

/// The stored word of a changed field.
pub fn field_word(f: GroupField) -> &'static str {
    word_of(&FIELDS, f)
}

/// The field of a stored word.
pub fn field_of(w: &str) -> Result<GroupField> {
    value_of(&FIELDS, w)
}

/// The stored word of an invitation state.
pub fn invitation_word(s: InvitationState) -> &'static str {
    word_of(&INVITATIONS, s)
}

/// The invitation state of a stored word.
pub fn invitation_of(w: &str) -> Result<InvitationState> {
    value_of(&INVITATIONS, w)
}
