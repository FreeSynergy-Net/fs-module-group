//! The rows of the nestings, the requests, the invitations and the effective members, and the words of their states.
//!
//! Pattern: Adapter (Projection) – the value objects of the contract as `RecordView`s by the field names of `catalog/forms.json`, as
//! `rows.rs` does for groups and members. The state words are the contract's own (`Pending`, `Accepted`, `Declined`, `Revoked`,
//! `Expired` for an invitation; `Pending`, `Approved`, `Declined`, `Withdrawn` for a request) in the lower case the type catalog asks of
//! a choice key (`pending`, ...); each word is said by the text object
//! `<type>.state.<word>` (`describe.rs`), never written into a label here. The id of a row is the record id; its `revision` is the
//! value a write command takes back as `expect`.

use fs_kernel_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_kernel_group_directory::groups::{
    EffectiveMember, Group, Invitation, InvitationState, Nesting, NestingMode, NestingRequest,
    NestingRequestKind, NestingSide, RequestState,
};
use fs_kernel_interfaces::module::RecordView;

use crate::args::record_id;
use crate::rows::{rfc, role_word, value};

/// The words of the three modes of an edge, as the commands take them.
pub const MODE_WORDS: [&str; 3] = ["bottom_up", "top_down", "single"];
/// The words of the side of a request: the group asked is the child or the parent.
pub const SIDE_WORDS: [&str; 2] = ["child", "parent"];
/// The words of the state of an invitation (the contract's, in the lower case of a choice key).
pub const INVITATION_STATES: [&str; 5] = ["pending", "accepted", "declined", "revoked", "expired"];
/// The words of the state of a nesting request (the contract's, in the lower case of a choice key).
pub const REQUEST_STATES: [&str; 4] = ["pending", "approved", "declined", "withdrawn"];
/// The words of how a request kind reads: a new edge, or a new mode of an edge.
pub const REQUEST_KINDS: [&str; 2] = ["link", "change-mode"];
/// The words of where an effective member comes from.
pub const ORIGIN_WORDS: [&str; 3] = ["direct", "inherited", "both"];

/// The three modes with their words: the ONE table the word of a mode and the mode of a word are read from.
const MODES: [(NestingMode, &str); 3] = [
    (NestingMode::BottomUp, MODE_WORDS[0]),
    (NestingMode::TopDown, MODE_WORDS[1]),
    (NestingMode::Single, MODE_WORDS[2]),
];

/// The word of a mode.
#[must_use]
pub fn mode_word(mode: NestingMode) -> &'static str {
    MODES
        .iter()
        .find(|(m, _)| *m == mode)
        .map_or(MODE_WORDS[0], |(_, w)| w)
}

/// The mode a word names, or `None`.
#[must_use]
pub fn mode_of(word: &str) -> Option<NestingMode> {
    MODES.iter().find(|(_, w)| *w == word).map(|(m, _)| *m)
}

fn side_word(side: NestingSide) -> &'static str {
    match side {
        NestingSide::AsChild => SIDE_WORDS[0],
        NestingSide::AsParent => SIDE_WORDS[1],
    }
}

/// The word of the state of an invitation.
#[must_use]
pub fn invitation_state(state: InvitationState) -> &'static str {
    INVITATION_STATES[match state {
        InvitationState::Pending => 0,
        InvitationState::Accepted => 1,
        InvitationState::Declined => 2,
        InvitationState::Revoked => 3,
        InvitationState::Expired => 4,
    }]
}

/// The word of the state of a nesting request.
#[must_use]
pub fn request_state(state: RequestState) -> &'static str {
    REQUEST_STATES[match state {
        RequestState::Pending => 0,
        RequestState::Approved => 1,
        RequestState::Declined => 2,
        RequestState::Withdrawn => 3,
    }]
}

fn person(view: &mut RecordView, path: &str, who: &PersonRef) {
    view.values.push(value(path, who.id.canonical()));
}

/// A row of a confirmed edge: `child`, `parent`, `mode`, `revision`, `linked`, `linkedBy`, `approvedBy`.
#[must_use]
pub fn nesting_row(n: &Nesting) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(n.id);
    view.values.push(value("child", record_id(n.child)));
    view.values.push(value("parent", record_id(n.parent)));
    view.values.push(value("mode", mode_word(n.mode)));
    view.values
        .push(value("revision", n.revision.number().to_string()));
    view.values.push(value("linked", rfc(n.linked)));
    person(&mut view, "linkedBy", &n.linked_by);
    if let Some(by) = &n.approved_by {
        person(&mut view, "approvedBy", by);
    }
    view
}

/// A row of a request: `child`, `parent`, `kind`, `mode` (the wanted one), `from` (the old mode of a change), `asked` (the side
/// that answers), `state`, `revision`, `requestedBy`, `requested`, `answeredBy`, `answered`.
#[must_use]
pub fn request_row(r: &NestingRequest) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(r.id);
    view.values.push(value("child", record_id(r.child)));
    view.values.push(value("parent", record_id(r.parent)));
    match &r.kind {
        NestingRequestKind::Link { mode } => {
            view.values.push(value("kind", REQUEST_KINDS[0]));
            view.values.push(value("mode", mode_word(*mode)));
        }
        NestingRequestKind::ChangeMode { from, to, .. } => {
            view.values.push(value("kind", REQUEST_KINDS[1]));
            view.values.push(value("mode", mode_word(*to)));
            view.values.push(value("from", mode_word(*from)));
        }
    }
    view.values.push(value("asked", side_word(r.asked)));
    view.values.push(value("state", request_state(r.state)));
    view.values
        .push(value("revision", r.revision.number().to_string()));
    person(&mut view, "requestedBy", &r.requested_by);
    view.values.push(value("requested", rfc(r.requested)));
    if let Some(by) = &r.answered_by {
        person(&mut view, "answeredBy", by);
    }
    if let Some(at) = r.answered {
        view.values.push(value("answered", rfc(at)));
    }
    view
}

/// A row of an invitation: `group`, `who`, `role`, `state` (an expired one reads `Expired`), `revision`, `expires`, `invitedBy`,
/// `sent`, `answered`.
#[must_use]
pub fn invitation_row(i: &Invitation) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(i.id);
    view.values.push(value("group", record_id(i.group)));
    person(&mut view, "who", &i.invitee);
    view.values.push(value("role", role_word(i.role.as_ref())));
    view.values.push(value("state", invitation_state(i.state)));
    view.values
        .push(value("revision", i.revision.number().to_string()));
    if let Some(at) = i.expires {
        view.values.push(value("expires", rfc(at)));
    }
    person(&mut view, "invitedBy", &i.invited_by);
    view.values.push(value("sent", rfc(i.sent)));
    if let Some(at) = i.answered {
        view.values.push(value("answered", rfc(at)));
    }
    view
}

/// A row of an effective member: `person` (the name, or the reference), `who`, `origin` (`direct`, `inherited`, `both`), `direct`
/// (the id of the own membership), `from` (once per source group the asker may read), `inherited` (how many sources, also hidden).
#[must_use]
pub fn effective_row(m: &EffectiveMember, shown: Option<&str>) -> RecordView {
    let mut view = RecordView::default();
    view.id = m.person.id.canonical();
    view.values
        .push(value("person", shown.unwrap_or(&m.person.id.canonical())));
    person(&mut view, "who", &m.person);
    let origin = match (m.direct.is_some(), m.inherited.is_empty()) {
        (true, true) => ORIGIN_WORDS[0],
        (false, _) => ORIGIN_WORDS[1],
        (true, false) => ORIGIN_WORDS[2],
    };
    view.values.push(value("origin", origin));
    if let Some(id) = m.direct {
        view.values.push(value("direct", record_id(id)));
    }
    for source in m.inherited.iter().filter_map(|i| i.from) {
        view.values.push(value("from", record_id(source)));
    }
    view.values
        .push(value("inherited", m.inherited.len().to_string()));
    view
}

/// A row of a group the tree names (an ancestor or a descendant): `name` and `kind`.
#[must_use]
pub fn tree_row(g: &Group) -> RecordView {
    let mut view = RecordView::default();
    view.id = record_id(g.id);
    view.values.push(value("name", &g.name));
    if let Some(kind) = &g.kind {
        view.values.push(value("kind", kind));
    }
    view
}
