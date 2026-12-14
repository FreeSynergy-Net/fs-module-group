//! What the module says about itself, and the refusals it speaks.
//!
//! Pattern: Adapter – the names of `catalog/forms.json` and `catalog/commands.json` as constants, and a failure of a call as the
//! `Refusal` of the module contract (`fs_kernel_interfaces::module`); the wrapper adds the prefix `form-source-`.

#![allow(clippy::field_reassign_with_default)] // `Refusal` is `#[non_exhaustive]`: built by Default plus assignment
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::forms::parse_key;
use fs_kernel_interfaces::module::Refusal;

/// Who the service says it is in `hello`; the module name, the contract and the socket name (`group.sock`).
pub const PROVIDER: &str = "group";
/// The level of `FormSource` this core says: 1 = page and invoke (the wrapper answers the levels above; nothing is logged for
/// taking back yet, so `revert` is `not-revertible` and `changes` is empty).
pub const LEVEL: u32 = 1;
/// The groups and the members as rows; `catalog/forms.json` declares it (twice, once per type) as `1.0.0`.
pub const FORM_ROWS: &str = "rows@1.0.0";
/// One group as a whole (scope = its id): the values a dialog starts with; declared as `1.2.0`.
pub const FORM_RECORD: &str = "single-record@1.2.0";
/// The scope of the groups in the form `rows@1.0.0`: `groups?text=..&trash=include|only` filters them (`reads.rs`).
pub const SCOPE_GROUPS: &str = "groups";
/// The scope of the members of one group: `members?group=urn:uuid:..&filter=current|former|all`.
pub const SCOPE_MEMBERS: &str = "members";
/// `group.get`: one group by id (read).
pub const COMMAND_GET: &str = "group.get";
/// `group.list`: groups by trash filter, paged (read).
pub const COMMAND_LIST: &str = "group.list";
/// `group.search`: groups by text and trash filter, paged (read).
pub const COMMAND_SEARCH: &str = "group.search";
/// `group.member.list`: the members of a group by filter, paged (read).
pub const COMMAND_MEMBER_LIST: &str = "group.member.list";
/// `group.create`: a new group, the asker its owner (write).
pub const COMMAND_CREATE: &str = "group.create";
/// `group.update`: rename a group and change its fields (write).
pub const COMMAND_UPDATE: &str = "group.update";
/// `group.delete`: a group to the trash (delete).
pub const COMMAND_DELETE: &str = "group.delete";
/// `group.restore`: a group back from the trash (write).
pub const COMMAND_RESTORE: &str = "group.restore";
/// `group.member.add`: a person joins a group (write).
pub const COMMAND_MEMBER_ADD: &str = "group.member.add";
/// `group.member.role`: the role of a member (write).
pub const COMMAND_MEMBER_ROLE: &str = "group.member.role";
/// `group.member.remove`: a member leaves (delete).
pub const COMMAND_MEMBER_REMOVE: &str = "group.member.remove";
/// The most rows of one page (and the page when the caller names no limit).
pub const PAGE_MAX: u32 = 500;

/// Which of its forms a key names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Served {
    /// `rows@1.0`: the groups (scope `groups`) or the members of one group (scope `members`).
    Rows,
    /// `single-record@1.2`: one group.
    Record,
}

/// The form a key `name@x.y` or `name@x.y.z` names (the patch does not count), if this module draws it.
pub(crate) fn served(form: &str) -> Option<Served> {
    let (name, v) = parse_key(form)?;
    match (name, v.major, v.minor) {
        ("rows", 1, 0) => Some(Served::Rows),
        ("single-record", 1, 2) => Some(Served::Record),
        _ => None,
    }
}

/// A refusal of `kind` (without the prefix of the wire), with its status and a reason for people.
pub(crate) fn refuse(kind: &str, status: u16, detail: impl Into<String>) -> Refusal {
    let mut r = Refusal::default();
    kind.clone_into(&mut r.kind);
    r.status = status;
    r.detail = detail.into();
    r
}

/// What the module offers on the SET of groups (a new group): the write commands it serves.
pub const MAY_SET: [&str; 1] = [COMMAND_CREATE];
/// What the module offers on the PAGE of the current members of ONE group: adding a member. The door and the provider still
/// decide each call; the page of former members offers nothing.
pub const MAY_MEMBERS_PAGE: [&str; 1] = [COMMAND_MEMBER_ADD];
/// What the module offers on every living GROUP row: rename, trash, and a new member.
pub const MAY_GROUP: [&str; 3] = [COMMAND_UPDATE, COMMAND_DELETE, COMMAND_MEMBER_ADD];
/// What the module offers on a GROUP row in the trash: the way back.
pub const MAY_TRASHED: [&str; 1] = [COMMAND_RESTORE];
/// What the module offers on every current MEMBER row (role, leave); a former member offers nothing.
pub const MAY_MEMBER: [&str; 2] = [COMMAND_MEMBER_ROLE, COMMAND_MEMBER_REMOVE];
/// `nesting.request`: a group asks to be nested under another, in a mode (write).
pub const COMMAND_NESTING_REQUEST: &str = "nesting.request";
/// `nesting.effect`: what an edge would change, without writing (read).
pub const COMMAND_NESTING_EFFECT: &str = "nesting.effect";
/// `nesting.list`: the confirmed edges of a group on one side (read).
pub const COMMAND_NESTING_LIST: &str = "nesting.list";
/// `nesting.requests`: the open requests a group is part of (read).
pub const COMMAND_NESTING_REQUESTS: &str = "nesting.requests";
/// `nesting.answer`: the asked side approves or declines a request (write).
pub const COMMAND_NESTING_ANSWER: &str = "nesting.answer";
/// `nesting.withdraw`: take a request back (write).
pub const COMMAND_NESTING_WITHDRAW: &str = "nesting.withdraw";
/// `nesting.mode`: change the mode of an edge (write).
pub const COMMAND_NESTING_MODE: &str = "nesting.mode";
/// `nesting.remove`: dissolve an edge (delete).
pub const COMMAND_NESTING_REMOVE: &str = "nesting.remove";
/// `group.ancestors`: every group above a group, all modes (read).
pub const COMMAND_GROUP_ANCESTORS: &str = "group.ancestors";
/// `group.descendants`: every group below a group, all modes (read).
pub const COMMAND_GROUP_DESCENDANTS: &str = "group.descendants";
/// `member.effective`: the direct and the inherited members of a group (read).
pub const COMMAND_MEMBER_EFFECTIVE: &str = "member.effective";
/// `invitation.send`: invite a person (or a proposed address) to a group (write).
pub const COMMAND_INVITATION_SEND: &str = "invitation.send";
/// `invitation.list`: the invitations of a group (read).
pub const COMMAND_INVITATION_LIST: &str = "invitation.list";
/// `invitation.mine`: the open invitations for the asker (read).
pub const COMMAND_INVITATION_MINE: &str = "invitation.mine";
/// `invitation.answer`: the invited person accepts or declines (write).
pub const COMMAND_INVITATION_ANSWER: &str = "invitation.answer";
/// `invitation.revoke`: take an invitation back (write).
pub const COMMAND_INVITATION_REVOKE: &str = "invitation.revoke";
/// The scope of the confirmed edges of one group: `nestings?group=urn:uuid:..&side=child|parent`.
pub const SCOPE_NESTINGS: &str = "nestings";
/// The scope of the requests a group is part of: `nesting-requests?group=urn:uuid:..&direction=incoming|outgoing`.
pub const SCOPE_NESTING_REQUESTS: &str = "nesting-requests";
/// The scope of the groups above a group: `ancestors?group=urn:uuid:..`.
pub const SCOPE_ANCESTORS: &str = "ancestors";
/// The scope of the groups below a group: `descendants?group=urn:uuid:..`.
pub const SCOPE_DESCENDANTS: &str = "descendants";
/// The scope of the direct and inherited members of a group: `effective?group=urn:uuid:..`.
pub const SCOPE_EFFECTIVE: &str = "effective";
/// The scope of the invitations of a group: `invitations?group=urn:uuid:..`.
pub const SCOPE_INVITATIONS: &str = "invitations";
/// The scope of the open invitations for the asker: `invitations-mine`.
pub const SCOPE_INVITATIONS_MINE: &str = "invitations-mine";
