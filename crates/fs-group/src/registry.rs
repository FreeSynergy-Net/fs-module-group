//! The `group_` domain for the shared layer: prefix, tables, steps.
//!
//! Pattern: Registry (a module reports its table family once; the layer creates the tables, writes them down and runs the steps
//! that are missing). One step (`Create`); a later change is a new step appended, with a fixture test (ADR 0086).
//!
//! Step 2 adds the nesting traits: `group_nesting` (the edge between two groups, with its mode, who linked it and who agreed; a
//! removed edge keeps its row with `until`) and `group_nesting_request` (the open or answered request for an edge or a mode change).
//!
//! Step 3 adds the rights: `group_grant` (a right on a group held by a person or a group; a revoked grant keeps its row with `until`).
//!
//! Step 4 adds the invitations: `group_invitation` (an invitation of a person to a group; an answered one keeps its row with its state).
//!
//! Tables: `group_group` (the group: name, kind, description, flags, owner of the envelope) and `group_membership` (the
//! membership: group, person by reference and art, role, `since`, `until`; status is derived, never stored).

use fs_objects::v5::Step;
use fs_objects::v5::envelope::Child;
use fs_objects::v5::registry::Domain;
use fs_objects::v5::spec::{
    Col,
    Logical::{Bool, Enum, Int, Iri, Ref, Text, Utc},
    Table,
};
use fs_objects::v5::tables::ART;

/// The table prefix of the module `group` (singular, like the module).
pub const PREFIX: &str = "group";

/// The visibility words of the contract (`Visibility`).
pub const VISIBILITY: &[&str] = &["everyone", "members", "managers"];

/// The nesting-mode words of the contract (`NestingMode`): the default for new edges below a group. Kept in step 1 so a group
/// reads back as it was written; the edges themselves come with the nesting traits.
pub const MODES: &[&str] = &["bottom_up", "top_down", "single"];

/// The group. Id and name/owner of the envelope are in `objects`; here the typed fields of the contract's `Group`.
pub const GROUP: Table = Table {
    name: "group_group",
    cols: &[
        Col::req("id", Ref),
        Col::req("name", Text),
        Col::opt("kind", Text),
        Col::opt("description", Text),
        Col::req("default_mode", Enum(MODES)),
        Col::req("visibility", Enum(VISIBILITY)),
        Col::req("sensitive", Bool),
        Col::req("mirror", Bool),
        Col::req("created", Utc),
        Col::req("updated", Utc),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "CHECK (sensitive = 0 OR mirror = 0)",
    ],
    indexes: &["CREATE INDEX IF NOT EXISTS group_group_name ON group_group (name)"],
};

/// One membership: a person (a profile or a real account) in a group, with a role and a period (`until` NULL = current).
pub const MEMBERSHIP: Table = Table {
    name: "group_membership",
    cols: &[
        Col::req("id", Ref),
        Col::req("grp", Ref),
        Col::req("person_id", Iri),
        Col::req("person_art", Enum(ART)),
        Col::opt("role", Text),
        Col::req("since", Utc),
        Col::opt("until", Utc),
        Col::req("added_by", Iri),
        Col::opt("from_invitation", Ref),
        Col::req("sequence", Int),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "FOREIGN KEY (grp) REFERENCES group_group(id)",
        "CHECK (until IS NULL OR until >= since)",
    ],
    indexes: &[
        "CREATE INDEX IF NOT EXISTS group_membership_group ON group_membership (grp, since)",
        "CREATE INDEX IF NOT EXISTS group_membership_person ON group_membership (person_id)",
        "CREATE UNIQUE INDEX IF NOT EXISTS group_membership_sequence ON group_membership (grp, sequence)",
    ],
};

/// The words of what a nesting request asks (`NestingRequestKind`).
pub const REQUEST_KINDS: &[&str] = &["link", "change_mode"];

/// The words of the side a nesting request asks (`NestingSide`).
pub const SIDES: &[&str] = &["child", "parent"];

/// The words of the life of a nesting request (`RequestState`).
pub const REQUEST_STATES: &[&str] = &["pending", "approved", "declined", "withdrawn"];

/// One edge: the child group belongs to the parent group, in a mode. `until` NULL = in force. Who linked it and who agreed are
/// persons (id and kind); `approved_by` is empty when the linking person managed both sides.
pub const NESTING: Table = Table {
    name: "group_nesting",
    cols: &[
        Col::req("id", Ref),
        Col::req("child", Ref),
        Col::req("parent", Ref),
        Col::req("mode", Enum(MODES)),
        Col::req("linked", Utc),
        Col::req("linked_by", Iri),
        Col::req("linked_by_art", Enum(ART)),
        Col::opt("approved_by", Iri),
        Col::opt("approved_by_art", Enum(ART)),
        Col::opt("until", Utc),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "FOREIGN KEY (child) REFERENCES group_group(id)",
        "FOREIGN KEY (parent) REFERENCES group_group(id)",
        "CHECK (child <> parent)",
    ],
    indexes: &[
        "CREATE INDEX IF NOT EXISTS group_nesting_child ON group_nesting (child)",
        "CREATE INDEX IF NOT EXISTS group_nesting_parent ON group_nesting (parent)",
    ],
};

/// One request between two groups: a new edge (`link`) or a change of the mode of an edge (`change_mode`, with the edge and the
/// mode it was asked from). `asked` is the side whose manager must answer.
pub const NESTING_REQUEST: Table = Table {
    name: "group_nesting_request",
    cols: &[
        Col::req("id", Ref),
        Col::req("child", Ref),
        Col::req("parent", Ref),
        Col::req("kind", Enum(REQUEST_KINDS)),
        Col::req("mode", Enum(MODES)),
        Col::opt("from_mode", Enum(MODES)),
        Col::opt("nesting", Ref),
        Col::req("asked", Enum(SIDES)),
        Col::req("state", Enum(REQUEST_STATES)),
        Col::req("requested", Utc),
        Col::req("requested_by", Iri),
        Col::req("requested_by_art", Enum(ART)),
        Col::opt("answered", Utc),
        Col::opt("answered_by", Iri),
        Col::opt("answered_by_art", Enum(ART)),
        Col::opt("edge_revision", Int),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "FOREIGN KEY (child) REFERENCES group_group(id)",
        "FOREIGN KEY (parent) REFERENCES group_group(id)",
        "FOREIGN KEY (nesting) REFERENCES group_nesting(id)",
    ],
    indexes: &[
        "CREATE INDEX IF NOT EXISTS group_nesting_request_child ON group_nesting_request (child)",
        "CREATE INDEX IF NOT EXISTS group_nesting_request_parent ON group_nesting_request (parent)",
    ],
};

/// The words of a right (`Right`): the stored form of a grant.
pub const RIGHTS: &[&str] = &["read", "add_members", "remove_members", "manage"];

/// One grant: `right` on the group `grp` held by `holder` (a person, a profile or a group, by id and kind). A revoked grant keeps
/// its row with `until`.
pub const GRANT: Table = Table {
    name: "group_grant",
    cols: &[
        Col::req("id", Ref),
        Col::req("grp", Ref),
        Col::req("holder_id", Iri),
        Col::req("holder_art", Enum(ART)),
        Col::req("right", Enum(RIGHTS)),
        Col::req("granted_by", Iri),
        Col::req("granted_by_art", Enum(ART)),
        Col::req("granted", Utc),
        Col::opt("until", Utc),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "FOREIGN KEY (grp) REFERENCES group_group(id)",
    ],
    indexes: &["CREATE INDEX IF NOT EXISTS group_grant_group ON group_grant (grp)"],
};

/// The words of the life of an invitation (`InvitationState`).
pub const INVITATION_STATES: &[&str] = &["pending", "accepted", "declined", "revoked", "expired"];

/// One invitation: `invitee` (a person, by id and kind) is invited to `grp` by `invited_by`, with an optional role and deadline.
/// The state stored is the answer; an open invitation past `expires` is READ as expired (nothing is stored for that).
pub const INVITATION: Table = Table {
    name: "group_invitation",
    cols: &[
        Col::req("id", Ref),
        Col::req("grp", Ref),
        Col::req("invitee_id", Iri),
        Col::req("invitee_art", Enum(ART)),
        Col::opt("role", Text),
        Col::req("state", Enum(INVITATION_STATES)),
        Col::opt("expires", Utc),
        Col::req("invited_by", Iri),
        Col::req("invited_by_art", Enum(ART)),
        Col::req("sent", Utc),
        Col::opt("answered", Utc),
    ],
    constraints: &[
        "PRIMARY KEY (id)",
        "FOREIGN KEY (id) REFERENCES objects(id) ON DELETE CASCADE",
        "FOREIGN KEY (grp) REFERENCES group_group(id)",
    ],
    indexes: &[
        "CREATE INDEX IF NOT EXISTS group_invitation_group ON group_invitation (grp, sent)",
        "CREATE INDEX IF NOT EXISTS group_invitation_invitee ON group_invitation (invitee_id)",
    ],
};

/// All tables of step 1.
pub const STEP1: [Table; 2] = [GROUP, MEMBERSHIP];

/// The tables of step 2 (the nesting traits).
pub const STEP2: [Table; 2] = [NESTING, NESTING_REQUEST];

/// The table of step 3 (the rights).
pub const STEP3: [Table; 1] = [GRANT];

/// The table of step 4 (the invitations).
pub const STEP4: [Table; 1] = [INVITATION];

/// Every table of the domain.
pub const ALL_TABLES: [Table; 6] = [
    GROUP,
    MEMBERSHIP,
    NESTING,
    NESTING_REQUEST,
    GRANT,
    INVITATION,
];

/// Dependent objects whose envelopes go with the group at the final delete: its memberships and invitations, and the edges and requests that
/// name it on either side (these tables name the group by a foreign key without `ON DELETE CASCADE`, so a group at the end of
/// its trash period would otherwise block the period run).
const CHILDREN: &[Child] = &[
    Child {
        table: "group_invitation",
        parent: "grp",
        object: "id",
    },
    Child {
        table: "group_grant",
        parent: "grp",
        object: "id",
    },
    Child {
        table: "group_membership",
        parent: "grp",
        object: "id",
    },
    Child {
        table: "group_nesting_request",
        parent: "child",
        object: "id",
    },
    Child {
        table: "group_nesting_request",
        parent: "parent",
        object: "id",
    },
    Child {
        table: "group_nesting",
        parent: "child",
        object: "id",
    },
    Child {
        table: "group_nesting",
        parent: "parent",
        object: "id",
    },
];

/// The domain of the module `group`.
pub const DOMAIN: Domain = Domain::new(
    PREFIX,
    "group: groups of people, their memberships and the nesting of groups",
    &ALL_TABLES,
    &[
        Step::Create(&STEP1),
        Step::Create(&STEP2),
        Step::Create(&STEP3),
        Step::Create(&STEP4),
    ],
)
.with_children(CHILDREN);
