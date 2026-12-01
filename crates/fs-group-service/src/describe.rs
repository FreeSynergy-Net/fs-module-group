//! The description of a group and of a membership: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`GroupType`] and [`MembershipType`] implement `DescribesType` from `fs-types`, so
//! `TypeRegistry::register::<T>()` puts them in the catalog the module serves. The fields are the text values of the rows and of
//! the single record (what this version of the module shows); labels are `group.<field>` and `membership.<field>`.

use fs_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of a group in the catalog (the AS2 type of what is stored).
pub const GROUP: &str = "Group";
/// The name of the type of a membership in the catalog.
pub const MEMBERSHIP: &str = "Membership";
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
            .field(field("state", BasicType::Text).read_only())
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
            .field(field("who", BasicType::Reference).read_only())
            .field(field("role", BasicType::Text))
            .field(field("since", BasicType::DateTime).read_only())
            .field(field("until", BasicType::DateTime).read_only())
    }
}
