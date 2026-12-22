//! The description of an effective member of a group (direct or inherited): what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`EffectiveMemberType`] implements `DescribesType`; labels are `effective-member.<field>`.

use crate::describe::{GROUP, MEMBERSHIP, PERSON, PROGRAM, field_label};
use crate::nest_rows::ORIGIN_WORDS;
use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of an effective member in the catalog.
pub const EFFECTIVE_MEMBER: &str = "EffectiveMember";

/// A person who is a member of a group directly or through the groups nested in it, once per person.
pub struct EffectiveMemberType;

impl DescribesType for EffectiveMemberType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&field_label("effective-member", name))
        };
        TypeDescription::new(
            EFFECTIVE_MEMBER,
            PROGRAM,
            "W3C ORG Membership (effective)",
            "effective-member",
        )
        .field(field("person", BasicType::Text).read_only())
        .field(
            field("who", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(
            field("origin", BasicType::Choice)
                .choices(&ORIGIN_WORDS)
                .read_only(),
        )
        .field(
            field("direct", BasicType::Reference)
                .target(MEMBERSHIP)
                .read_only(),
        )
        .field(
            field("from", BasicType::Reference)
                .target(GROUP)
                .read_only(),
        )
        .field(field("inherited", BasicType::Integer).read_only())
    }
}
