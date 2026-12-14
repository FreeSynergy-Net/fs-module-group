//! The text arguments of the commands on nestings and invitations, and the rows, sides and answers they name.
//!
//! Pattern: Builder (small checks) – as `write_args.rs`: every value is text, an invalid one is a refusal with its field. A word
//! of a choice (`side`, `answer`) is read from ONE table with the contract value next to it. The revision a write takes is the
//! `expect` of the call (the contract's compare-and-set field: "the revision the caller saw"), never an argument that could be
//! mistaken for something else; a write without it is refused, so nothing is changed on a row the caller did not see.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{
    InvitationAnswer, NestingSide, RequestAnswer, RequestSide,
};
use fs_kernel_interfaces::module::{Invocation, Refusal, RevisionToken};

use crate::args::{bad, id_of};

/// The arguments `nesting.request` takes: the child group, the parent group, the mode.
pub const NESTING_REQUEST_ARGS: [&str; 3] = ["child", "parent", "mode"];
/// The arguments `nesting.effect` takes: the same as `nesting.request`.
pub const NESTING_EFFECT_ARGS: [&str; 3] = NESTING_REQUEST_ARGS;
/// The arguments `nesting.list` takes: the group, which side, paging.
pub const NESTING_LIST_ARGS: [&str; 4] = ["group", "side", "cursor", "limit"];
/// The arguments `nesting.requests` takes: the group, which direction, paging.
pub const NESTING_REQUESTS_ARGS: [&str; 4] = ["group", "direction", "cursor", "limit"];
/// The arguments `nesting.answer` takes: the request and the answer (and `expect`).
pub const NESTING_ANSWER_ARGS: [&str; 2] = ["request", "answer"];
/// The arguments `nesting.withdraw` takes: the request (and `expect`).
pub const NESTING_WITHDRAW_ARGS: [&str; 1] = ["request"];
/// The arguments `nesting.mode` takes: the edge and the new mode (and `expect`).
pub const NESTING_MODE_ARGS: [&str; 2] = ["nesting", "mode"];
/// The arguments `nesting.remove` takes: the edge (and `expect`).
pub const NESTING_REMOVE_ARGS: [&str; 1] = ["nesting"];
/// The arguments `group.ancestors` and `group.descendants` take: the group, paging.
pub const GROUP_TREE_ARGS: [&str; 3] = ["group", "cursor", "limit"];
/// The arguments `member.effective` takes: the group, paging.
pub const MEMBER_EFFECTIVE_ARGS: [&str; 3] = ["group", "cursor", "limit"];
/// The arguments `invitation.send` takes: the group, the person or her address, the role, the end.
pub const INVITATION_SEND_ARGS: [&str; 5] = ["group", "person", "address", "role", "expires"];
/// The arguments `invitation.list` takes: the group, paging.
pub const INVITATION_LIST_ARGS: [&str; 3] = ["group", "cursor", "limit"];
/// The arguments `invitation.mine` takes: paging.
pub const INVITATION_MINE_ARGS: [&str; 2] = ["cursor", "limit"];
/// The arguments `invitation.answer` takes: the invitation and the answer (and `expect`).
pub const INVITATION_ANSWER_ARGS: [&str; 2] = ["invitation", "answer"];
/// The arguments `invitation.revoke` takes: the invitation (and `expect`).
pub const INVITATION_REVOKE_ARGS: [&str; 1] = ["invitation"];

/// The words of the answer to a nesting request.
pub const REQUEST_ANSWERS: [&str; 2] = ["approve", "decline"];
/// The words of the direction of a request seen from a group.
pub const DIRECTION_WORDS: [&str; 2] = ["incoming", "outgoing"];
/// The words of the answer to an invitation.
pub const INVITATION_ANSWERS: [&str; 2] = ["accept", "decline"];

/// The word in `words` the text names, as its position (the callers hold the contract value at the same position).
fn position(field: &str, text: Option<&str>, words: &[&str]) -> Result<usize, Refusal> {
    let text = text
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| bad(field, format!("is missing ({})", words.join(", "))))?;
    words
        .iter()
        .position(|w| *w == text)
        .ok_or_else(|| bad(field, format!("is {}", words.join(" or "))))
}

fn given<'a>(got: &'a BTreeMap<String, String>, key: &str) -> Option<&'a str> {
    got.get(key).map(String::as_str)
}

/// The side of the edges a `side` word names: `child` (the group is the child, so the edges go to its parents) or `parent`.
pub(crate) fn side_of(got: &BTreeMap<String, String>) -> Result<NestingSide, Refusal> {
    let sides = [NestingSide::AsChild, NestingSide::AsParent];
    Ok(sides[position("side", given(got, "side"), &crate::nest_rows::SIDE_WORDS)?])
}

/// The direction of the requests a `direction` word names.
pub(crate) fn direction_of(got: &BTreeMap<String, String>) -> Result<RequestSide, Refusal> {
    let sides = [RequestSide::Incoming, RequestSide::Outgoing];
    Ok(sides[position("direction", given(got, "direction"), &DIRECTION_WORDS)?])
}

/// The answer to a nesting request.
pub(crate) fn request_answer_of(got: &BTreeMap<String, String>) -> Result<RequestAnswer, Refusal> {
    let all = [RequestAnswer::Approve, RequestAnswer::Decline];
    Ok(all[position("answer", given(got, "answer"), &REQUEST_ANSWERS)?])
}

/// The answer to an invitation.
pub(crate) fn invitation_answer_of(
    got: &BTreeMap<String, String>,
) -> Result<InvitationAnswer, Refusal> {
    let all = [InvitationAnswer::Accept, InvitationAnswer::Decline];
    Ok(all[position("answer", given(got, "answer"), &INVITATION_ANSWERS)?])
}

/// The id of the row (`field`: a request, an edge, an invitation) the record or the argument names (the same one).
pub(crate) fn row_of(
    c: &Invocation,
    got: &BTreeMap<String, String>,
    field: &str,
) -> Result<ObjectId, Refusal> {
    let named = |t: Option<&str>| {
        t.map(str::trim)
            .filter(|t| !t.is_empty())
            .map(|t| id_of(t).ok_or_else(|| bad(field, "is no id (urn:uuid:...)")))
            .transpose()
    };
    match (named(c.record.as_deref())?, named(given(got, field))?) {
        (Some(a), Some(b)) if a != b => Err(bad(field, "`record` and the argument differ")),
        (a, b) => a
            .or(b)
            .ok_or_else(|| bad(field, "is missing (or the record)")),
    }
}

/// The revision the caller saw: the `expect` of the call. A write without it is refused.
pub(crate) fn expected_of(c: &Invocation) -> Result<Revision, Refusal> {
    let text = c
        .expect
        .as_ref()
        .map(RevisionToken::wire)
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            bad(
                "expect",
                "is missing: the revision of the row you saw (its `revision`)",
            )
        })?;
    text.parse::<u64>()
        .map(Revision)
        .map_err(|_| bad("expect", "is the revision number of the row you saw"))
}
