//! The description of a request between two groups (a new edge, or a new mode of an edge): what a generated frontend is told.
//!
//! Pattern: Registry entry (trait first) – [`NestingRequestType`] implements `DescribesType`; labels are `nesting-request.<field>`;
//! the words of `state` are the contract's (`nest_rows::REQUEST_STATES`).

use crate::describe::{GROUP, PERSON, PROGRAM, field_label};
use crate::nest_rows::{REQUEST_KINDS, REQUEST_STATES, SIDE_WORDS};
use fs_kernel_types::{BasicType, DescribesType, FieldDescription, TypeDescription};

/// The name of the type of a request in the catalog.
pub const NESTING_REQUEST: &str = "NestingRequest";

/// A request to the side of an edge that has not agreed yet (AS2 `Offer`, as far as this module shows it).
pub struct NestingRequestType;

impl DescribesType for NestingRequestType {
    fn describe() -> TypeDescription {
        let field = |name: &str, basic| {
            FieldDescription::new(name, basic).label(&field_label("nesting-request", name))
        };
        TypeDescription::new(
            NESTING_REQUEST,
            PROGRAM,
            "ActivityStreams 2 Offer",
            "nesting-request",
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
        .field(
            field("kind", BasicType::Choice)
                .choices(&REQUEST_KINDS)
                .read_only(),
        )
        .field(field("mode", BasicType::Text).read_only())
        .field(field("from", BasicType::Text).read_only())
        .field(
            field("asked", BasicType::Choice)
                .choices(&SIDE_WORDS)
                .read_only(),
        )
        .field(
            field("state", BasicType::Choice)
                .choices(&REQUEST_STATES)
                .read_only(),
        )
        .field(field("revision", BasicType::Integer).read_only())
        .field(
            field("requestedBy", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(field("requested", BasicType::DateTime).read_only())
        .field(
            field("answeredBy", BasicType::Reference)
                .target(PERSON)
                .read_only(),
        )
        .field(field("answered", BasicType::DateTime).read_only())
    }
}
