//! The description of a group and of a membership: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`GroupType`] and [`MembershipType`] implement `DescribesType` from `fs-types`, so
//! `TypeRegistry::register::<T>()` puts them in the catalog the module serves. The fields are the text values of the rows and of
//! the single record (what this version of the module shows); labels are `group.<field>` and `membership.<field>`.

use crate::rows::STATE_TRASH;
use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of a group in the catalog (the AS2 type of what is stored).
pub const GROUP: &str = "Group";
/// The name of the type of a membership in the catalog.
pub const MEMBERSHIP: &str = "Membership";
/// The type of a person in the catalog of the module person: the target of `Membership.who`.
pub const PERSON: &str = "Person";
/// The words of `role` in a row (`role_word` of `rows.rs`): the owner, a manager, a member.
pub const ROLE_WORDS: [&str; 3] = ["owner", "manager", "member"];
/// The label of the field `name` of the type labelled `label`: a translation key is lower case, so `linkedBy` is `<label>.linked-by`.
#[must_use]
pub fn field_label(label: &str, name: &str) -> String {
    let mut key = format!("{label}.");
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            key.push('-');
        }
        key.push(c.to_ascii_lowercase());
    }
    key
}

/// The module that owns them (ADR 0050).
pub const PROGRAM: &str = "fs-group";

/// The group as a data type: the AS2 `Group`, as far as this module shows it.
pub struct GroupType;

impl DescribesType for GroupType {
    fn describe() -> TypeDescription {
        let field =
            |name: &str, basic| FieldDescription::new(name, basic).label(&format!("group.{name}"));
        TypeDescription::new(GROUP, PROGRAM, "ActivityStreams 2 Group", "group")
            .field(field("name", BasicType::Text).required())
            .field(field("kind", BasicType::Text))
            .field(field("description", BasicType::MultilineText))
            .field(field("created", BasicType::DateTime).read_only())
            .field(field("members", BasicType::Integer).read_only())
            .field(
                field("state", BasicType::Choice)
                    .choices(&[STATE_TRASH])
                    .read_only(),
            )
    }
}

/// The membership as a data type: W3C ORG `Membership` (a person in a group, with a role and a time), as an AS2 `Relationship`.
pub struct MembershipType;

impl DescribesType for MembershipType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&format!("membership.{name}"))
        };
        TypeDescription::new(MEMBERSHIP, PROGRAM, "W3C ORG Membership", "membership")
            .field(field("person", BasicType::Text).read_only())
            .field(
                field("who", BasicType::Reference)
                    .target(PERSON)
                    .read_only(),
            )
            .field(field("role", BasicType::Choice).choices(&ROLE_WORDS))
            .field(field("since", BasicType::DateTime).read_only())
            .field(field("until", BasicType::DateTime).read_only())
    }
}
