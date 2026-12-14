//! Errors of the contract and of a call as the refusals of the module contract.
//!
//! Pattern: Adapter – an `Error` of the traits `GroupRecords` and `GroupMemberships` as the `Refusal` of the module contract,
//! each with its status and its reason (no text of the contract is parsed, only its variants).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_group_directory::groups::{Error, Missing, Unreachable};
use fs_interfaces::module::{Invocation, Refusal};

use crate::forms::refuse;

/// None of the commands knows a compare-and-set yet: an `expect` is refused, never silently dropped.
///
/// # Errors
/// `unsupported` 501 when `expect` is given.
pub fn no_expect(c: &Invocation) -> Result<(), Refusal> {
    if c.expect.is_some() {
        return Err(refuse(
            "unsupported",
            501,
            format!(
                "{} has no compare-and-set yet: `expect` is not taken",
                c.command
            ),
        ));
    }
    Ok(())
}

/// An error of the contract as the refusal of the module contract, with its reason.
#[must_use]
pub fn refusal_of(e: &Error) -> Refusal {
    match e {
        Error::Invalid(problems) => {
            let text: Vec<String> = problems
                .iter()
                .map(|p| format!("{:?}: {:?}", p.field, p.problem))
                .collect();
            refuse("rejected", 422, text.join("; "))
        }
        Error::NotFound(Missing::Group(_)) => refuse("unknown-record", 404, "no such group"),
        Error::NotFound(Missing::Person(_)) => refuse("unknown-record", 404, "no such person"),
        Error::NotFound(_) => refuse("unknown-record", 404, "no such record"),
        Error::Changed { current } => refuse(
            "conflict",
            409,
            format!("changed by someone else (revision {})", current.0),
        ),
        Error::Forbidden { right, .. } => {
            refuse("forbidden", 403, format!("not allowed: {right:?}"))
        }
        Error::Withheld { .. } => refuse("forbidden", 403, "the group is withheld from you"),
        // a known limit (no way to the module person, or it does not answer), not a fault of this module
        Error::Unavailable(Unreachable::People) => refuse(
            "people-unavailable",
            503,
            "no way to the people: the person module is not linked or does not answer, so nobody can be added",
        ),
        Error::Unavailable(why) => refuse(
            "internal",
            500,
            format!("a part the module needs is not there: {why:?}"),
        ),
        Error::Storage(_) => refuse("internal", 500, "the store of the module failed"),
        other => refuse("rejected", 422, format!("refused: {other:?}")),
    }
}

/// An error of the role `PersonLookup` as the refusal of the module contract: a person line that is down is a known limit, an
/// address of several holders is a conflict, nothing else is passed on in words.
#[must_use]
pub fn refusal_of_lookup(e: &fs_person_directory::Error) -> Refusal {
    use fs_person_directory::Error as Lookup;
    match e {
        Lookup::Unavailable(_) => refuse(
            "people-unavailable",
            503,
            "no way to the people: the person module is not linked or does not answer, so nobody can be added",
        ),
        Lookup::AmbiguousAddress(_) => refuse(
            "rejected",
            409,
            "this address belongs to more than one entry: nobody is invited by it",
        ),
        Lookup::Forbidden { .. } => refuse("forbidden", 403, "not allowed"),
        _ => refuse("rejected", 422, "the module person refused the address"),
    }
}
