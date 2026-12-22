//! `LocalGroups`: the provider of the `groups` contract (crate `fs-kernel-group-directory` of fs-kernel-interfaces) over typed v5 tables.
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

pub(crate) mod ai_rule;
pub mod as2;
pub(crate) mod asker;
pub(crate) mod check;
pub mod codec;
pub(crate) mod edge_mode;
pub(crate) mod grants;
pub(crate) mod history;
pub(crate) mod history_codec;
pub(crate) mod history_words;
pub(crate) mod holding;
pub(crate) mod index;
pub(crate) mod index_load;
#[cfg(test)]
mod index_tests;
pub(crate) mod invitation_status;
pub(crate) mod invite_write;
pub(crate) mod keeper;
#[cfg(test)]
mod keeper_tests;
pub(crate) mod nest_error;
pub(crate) mod nest_load;
pub(crate) mod nest_write;
pub(crate) mod ops_group;
pub(crate) mod ops_invite;
pub(crate) mod ops_invite_answer;
pub(crate) mod ops_member;
pub(crate) mod ops_member_check;
pub(crate) mod ops_nest;
pub(crate) mod ops_nest_request;
pub(crate) mod ops_right;
#[cfg(test)]
mod ops_right_tests;
pub(crate) mod ops_trash;
pub(crate) mod owner;
pub(crate) mod pending;
pub mod provider;
pub(crate) mod provider_invite;
pub(crate) mod provider_members;
pub(crate) mod provider_nest;
pub(crate) mod provider_records;
pub(crate) mod provider_rights;
pub(crate) mod query;
pub(crate) mod query_invite;
pub(crate) mod query_log;
pub(crate) mod query_member;
pub(crate) mod query_nest;
pub(crate) mod query_right;
pub mod registry;
pub(crate) mod restore_edges;
pub mod rights;
#[cfg(test)]
mod rights_cold_tests;
#[cfg(test)]
pub(crate) mod rights_tests;
pub mod roles;
#[cfg(test)]
mod row_shape_tests;
pub(crate) mod rows;
pub(crate) mod rows_invitation;
pub(crate) mod rows_member;
pub(crate) mod rows_nesting;
pub(crate) mod rows_request;
pub(crate) mod standing;
pub mod store;
#[cfg(test)]
mod test_fx;
pub(crate) mod tx;
pub(crate) mod visibility;

pub use provider::{Clock, LocalGroups};
pub use store::Store;
