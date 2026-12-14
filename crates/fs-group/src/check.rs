//! The input checks of a group's fields: the contract's own checks (`fs_kernel_group_directory::validate`), put together per field.
//!
//! Pattern: Specification (small pure checks; the contract owns them, this module only chooses which fields to run them on,
//! so there is no copy of a rule).

use fs_kernel_group_directory::groups::{Error, Field, FieldProblem, Result};
use fs_kernel_group_directory::validate::{NAME_MAX, TEXT_MAX, mirror, reserved, text};

/// The name: not empty, short, not the reserved name of the operators.
pub fn name(value: &str, out: &mut Vec<FieldProblem>) {
    text(Field::Name, value, NAME_MAX, out);
    reserved(Field::Name, value, out);
}

/// The kind (free word, optional): a good text, not reserved.
pub fn kind(value: Option<&str>, out: &mut Vec<FieldProblem>) {
    if let Some(v) = value {
        text(Field::Kind, v, NAME_MAX, out);
    }
    reserved(Field::Kind, value.unwrap_or(""), out);
}

/// The description (optional): a good text.
pub fn description(value: Option<&str>, out: &mut Vec<FieldProblem>) {
    if let Some(v) = value {
        text(Field::Description, v, TEXT_MAX, out);
    }
}

/// `mirror` together with `sensitive` (a sensitive group is never mirrored).
pub fn mirrored(on: bool, sensitive: bool, out: &mut Vec<FieldProblem>) {
    mirror(on, sensitive, out);
}

/// `Ok` when nothing was found, else `Invalid` with every problem.
///
/// # Errors
/// `Invalid` with the problems.
pub fn done(problems: Vec<FieldProblem>) -> Result<()> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(Error::Invalid(problems))
    }
}
