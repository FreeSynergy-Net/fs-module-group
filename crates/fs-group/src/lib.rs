//! `LocalGroups`: the provider of the `groups` contract (crate `fs-group-directory` of fs-interfaces) over typed v5 tables.
//!
//! Pattern: Repository (the group is the aggregate root, its memberships live and die with it; one provider over a small
//! typed store) + Interface Segregation (the contract is cut into narrow traits; this crate implements them step by step).
//! Work package G1 is the frame (constants, domain, store adapter, error mapping); G2 is `GroupRecords` (the group itself:
//! list, read, create as owner, change, trash, restore); G3 is `GroupMemberships` (who belongs, with which role, since when, until when).
//!
//! Responsibility: the one source of truth for groups of people and who belongs to them, since when, with which role.
//! NOT here: persons and contact data (module person), accounts and login (Kanidm), contracts, rights of a member's role.

// Allowed for the whole crate (as the module event): the errors of the small row readers are the one `Storage` word, said once
// in `codec`; a doc line per reader would repeat it.
#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

pub mod as2;
pub mod asker;
pub mod check;
pub mod codec;
pub mod edge_mode;
pub mod nest_error;
pub mod nest_load;
pub mod nest_write;
pub mod ops_group;
pub mod ops_member;
pub mod ops_member_check;
pub mod ops_nest;
pub mod ops_nest_request;
pub mod ops_trash;
pub mod owner;
pub mod pending;
pub mod provider;
pub mod provider_members;
pub mod provider_nest;
pub mod provider_records;
pub mod query;
pub mod query_member;
pub mod query_nest;
pub mod registry;
pub mod roles;
pub mod rows;
pub mod rows_member;
pub mod rows_nesting;
pub mod rows_request;
pub mod standing;
pub mod store;
pub mod tx;

pub use provider::{Clock, LocalGroups};
pub use store::Store;
