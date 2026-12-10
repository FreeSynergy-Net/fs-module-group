//! The ActivityStreams 2 shapes of the objects of this module (one place).
//!
//! Pattern: Registry (constants). Copied from `repo/consts.rs` of fs-groups-core (tag v0.0.2): the shapes of the stages so far
//! (group, membership, nesting, grant, invitation); delegations and the rest come with their work packages.

/// AS2 type of a group envelope (ADR 0020).
pub const GROUP_TYPE: &str = "Group";
/// AS2 type of a membership: a `Relationship` in the form of W3C `org:Membership` (agent + organisation + role + `memberDuring`).
pub const MEMBERSHIP_TYPE: &str = "Relationship";
/// The W3C ORG class a membership relationship is shaped after.
pub const ORG_MEMBERSHIP: &str = "org:Membership";
/// `context` of all objects of this module (the table prefix, singular: module `group`).
pub const CONTEXT: &str = "group";
/// Media type of the AS2 form of an object.
pub const AS2_TYPE: &str = "application/activity+json";
/// AS2 type of a nesting edge between two groups: a `Relationship` (the child group is part of the parent group).
pub const NESTING_TYPE: &str = "Relationship";
/// AS2 type of a request for such an edge or for a change of its mode: an `Offer` to the other side.
pub const NESTING_REQUEST_TYPE: &str = "Offer";
/// AS2 type of a grant: a `Relationship` (the holder holds a right at the group).
pub const GRANT_TYPE: &str = "Relationship";
/// AS2 type of an invitation: an `Invite` activity (the inviter invites the invitee to the group).
pub const INVITATION_TYPE: &str = "Invite";
