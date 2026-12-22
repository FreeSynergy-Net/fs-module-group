//! Errors of the contract and of a call as the refusals of the module contract.
//!
//! Pattern: Adapter – an `Error` of the traits `GroupRecords` and `GroupMemberships` as the `Refusal` of the module contract,
//! each with its status and its reason (no text of the contract is parsed, only its variants).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_group_directory::groups::{Error, Missing, Unreachable};
use fs_kernel_interfaces::module::{Invocation, Refusal};
use fs_kernel_interfaces::object::Keyed as _;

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

/// The one sentence of the refusal when the module person does not say clearly that a contact is a human (an open or missing mark).
pub const MARK_AS_PERSON: &str = "mark this contact as a person first";

/// The two causes of a `Forbidden` of the provider (rule `provider-right`): the asker is not named a human by the module person
/// (a mark that is unknown, a names route that refuses or is down, or an AI), or the asker does not hold the right.
pub const HUMAN_OR_RIGHT: &str = "the person module did not name the asker a human (no name, unreadable mark or an AI), or the right is not held";

/// The one log line of a refused command: the command (escaped, cut), the rule (the kind of the refusal), its status and a FIXED
/// reason code. The free text of a refusal (`detail`) is never logged: it can echo what the caller typed (a group name, an
/// argument path, a debug print), so the line holds no name, id or address of a person and cannot be forged by a newline.
#[must_use]
pub fn log_line(command: &str, why: &Refusal) -> String {
    let command: String = command.chars().take(MAX_COMMAND).collect();
    let reason = if why.detail().ends_with(&format!("({HUMAN_OR_RIGHT})")) {
        "asker-not-named-human-or-right-not-held"
    } else {
        "see-the-host-line"
    };
    format!(
        "{}: refused command={command:?} rule={} status={} reason={reason}",
        crate::build::NAME,
        why.kind().key(),
        status_code(why),
    )
}

/// The longest command text a log line shows.
const MAX_COMMAND: usize = 64;

fn status_code(why: &Refusal) -> String {
    format!("{:?}", why.status())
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
            format!("changed by someone else (revision {})", current.number()),
        ),
        Error::Forbidden { right, .. } => refuse(
            "forbidden",
            403,
            format!("not allowed: {right:?} ({HUMAN_OR_RIGHT})"),
        ),
        Error::Withheld { .. } => refuse("forbidden", 403, "the group is withheld from you"),
        // a known limit (no way to the module person, or it does not answer), not a fault of this module
        Error::Unavailable(Unreachable::People) => refuse(
            "people-unavailable",
            503,
            "no way to the people: the person module is not linked or does not answer, so nobody can be added",
        ),
        // the module person did not say clearly that this contact is a human: nothing is guessed, nobody is added
        Error::AiStatusUnknown => refuse("rejected", 422, MARK_AS_PERSON),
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
pub fn refusal_of_lookup(e: &fs_kernel_person_directory::Error) -> Refusal {
    use fs_kernel_person_directory::Error as Lookup;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_create_says_rule_status_and_reason_in_one_line_without_a_person() {
        let why = refuse(
            "forbidden",
            403,
            format!("not allowed: Manage ({HUMAN_OR_RIGHT})"),
        );
        let line = log_line("group.create", &why);
        assert!(
            line.starts_with("fs-group-service: refused command=\"group.create\" rule=forbidden"),
            "{line}"
        );
        assert!(
            line.contains("Status(403)")
                && line.contains("asker-not-named-human-or-right-not-held"),
            "{line}"
        );
        assert_eq!(line.lines().count(), 1);
    }

    #[test]
    fn an_open_human_mark_is_refused_with_the_one_plain_sentence() {
        let said = refusal_of(&Error::AiStatusUnknown);
        assert_eq!(said.detail(), "mark this contact as a person first");
        assert_eq!(said.status().code(), 422);
        // the no-route case keeps its own sentence
        let down = refusal_of(&Error::Unavailable(Unreachable::People));
        assert!(down.detail().starts_with("no way to the people"));
    }

    #[test]
    fn a_detail_with_a_newline_stays_one_log_line() {
        let why = refuse(
            "rejected",
            422,
            "bad\nfs-group-service: refused command=forged",
        );
        let line = log_line("group.create", &why);
        assert_eq!(line.lines().count(), 1, "{line}");
        assert!(!line.contains("forged"), "{line}");
        let line = log_line("x\nfs-group-service: forged", &why);
        assert_eq!(line.lines().count(), 1, "{line}");
    }

    #[test]
    fn a_typed_group_name_never_reaches_the_log() {
        let why = refuse("rejected", 422, "no group \"Anna Meier\"");
        assert!(!log_line("group.get", &why).contains("Anna"));
        let why = refuse("rejected", 422, "refused: Other(\"Anna Meier\")");
        assert!(!log_line("group.get", &why).contains("Anna"));
    }
}
