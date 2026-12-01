//! The `group_` domain for the shared layer: prefix, tables, steps.
//!
//! Pattern: Registry (a module reports its table family once; the layer creates the tables, writes them down and runs the steps
//! that are missing). One step (`Create`); a later change is a new step appended, with a fixture test (ADR 0086).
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

/// All tables of step 1.
pub const STEP1: [Table; 2] = [GROUP, MEMBERSHIP];

/// Dependent objects whose envelopes go with the group at the final delete: its memberships (`group_membership.grp` is a
/// foreign key without `ON DELETE CASCADE`, so a group at the end of its trash period would otherwise block the period run).
const CHILDREN: &[Child] = &[Child {
    table: "group_membership",
    parent: "grp",
    object: "id",
}];

/// The domain of the module `group`.
pub const DOMAIN: Domain = Domain::new(
    PREFIX,
    "group: groups of people and their memberships",
    &STEP1,
    &[Step::Create(&STEP1)],
)
.with_children(CHILDREN);
