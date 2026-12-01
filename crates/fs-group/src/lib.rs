//! `LocalGroups`: the provider of the `groups` contract (crate `fs-group-directory` of fs-interfaces) over typed v5 tables.
//!
//! Pattern: Repository (the group is the aggregate root, its memberships live and die with it; one provider over a small
//! typed store) + Interface Segregation (the contract is cut into narrow traits; this crate implements them step by step).
//! Work package G1 is the frame only: constants, domain, store adapter, error mapping. No provider yet (G2: `GroupRecords`,
//! G3: `GroupMemberships`).
//!
//! Responsibility: the one source of truth for groups of people and who belongs to them, since when, with which role.
//! NOT here: persons and contact data (module person), accounts and login (Kanidm), contracts, rights of a member's role.

pub mod as2;
pub mod codec;
pub mod registry;
pub mod store;
