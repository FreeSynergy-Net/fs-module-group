//! The description of an invitation to a group: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`InvitationType`] implements `DescribesType`; labels are `invitation.<field>`; the words of
//! `state` are the contract's (`Pending`, `Accepted`, `Declined`, `Revoked`, `Expired`), the roles are the ones of a membership.

use crate::describe::{GROUP, PERSON, PROGRAM, ROLE_WORDS, field_label};
use crate::nest_rows::INVITATION_STATES;
use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of an invitation in the catalog.
pub const INVITATION: &str = "Invitation";

/// An invitation of a person to a group (AS2 `Invite`).
pub struct InvitationType;

impl DescribesType for InvitationType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&field_label("invitation", name))
        };
        TypeDescription::new(
            INVITATION,
            PROGRAM,
            "ActivityStreams 2 Invite",
            "invitation",
        )
        .field(
            field("group", BasicType::Reference)
                .target(GROUP)
                .read_only(),
        )
        .field(
            field("who", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(
            field("role", BasicType::Choice)
                .choices(&ROLE_WORDS)
                .read_only(),
        )
        .field(
            field("state", BasicType::Choice)
                .choices(&INVITATION_STATES)
                .read_only(),
        )
        .field(field("revision", BasicType::Integer).read_only())
        .field(field("expires", BasicType::DateTime).read_only())
        .field(
            field("invitedBy", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(field("sent", BasicType::DateTime).read_only())
        .field(field("answered", BasicType::DateTime).read_only())
    }
}
