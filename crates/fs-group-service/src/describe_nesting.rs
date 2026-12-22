//! The description of a confirmed edge between two groups: what a generated frontend is told (ADR 0066).
//!
//! Pattern: Registry entry (trait first) – [`NestingType`] implements `DescribesType`; labels are `nesting.<field>`; the words of the
//! mode is a text: its words are the ones the commands take (`nest_rows::MODE_WORDS`), said by the choices of the commands
//! (`group.choice.mode.<word>`), because a choice key of the catalog cannot hold the underscore of `bottom_up`.

use crate::describe::{GROUP, PERSON, PROGRAM, field_label};
use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of an edge in the catalog.
pub const NESTING: &str = "Nesting";

/// The edge "child belongs to parent" with its mode (AS2 `Relationship`, as far as this module shows it).
pub struct NestingType;

impl DescribesType for NestingType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&field_label("nesting", name))
        };
        TypeDescription::new(
            NESTING,
            PROGRAM,
            "ActivityStreams 2 Relationship",
            "nesting",
        )
        .field(
            field("child", BasicType::Reference)
                .target(GROUP)
                .read_only(),
        )
        .field(
            field("parent", BasicType::Reference)
                .target(GROUP)
                .read_only(),
        )
        .field(field("mode", BasicType::Text).read_only())
        .field(field("revision", BasicType::Integer).read_only())
        .field(field("linked", BasicType::DateTime).read_only())
        .field(
            field("linkedBy", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(
            field("approvedBy", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
    }
}
