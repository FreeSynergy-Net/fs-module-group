//! `fs-group-service`: the group module as a service (one process per person) over fs-rpc. It serves the form source of the module
//! `group` as `Guarded<GroupCore<G>>` (rights: `GroupRules`): the forms `rows@1.0.0` (the groups and the members of a group) and
//! `single-record@1.2.0` (one group) and the reads `group.get`, `group.list`, `group.search` and `group.member.list`. The groups are
//! the traits `GroupRecords` and `GroupMemberships` (here `LocalGroups` of `fs-group`, or the sample data of `FakeGroups` with
//! `--sample`, read only). Every command is one handler object (`handler.rs`).
//!
//! Nobody names the actor: the connection only decides who may call (fs-rpc admits the same user, read from the system), the owner is
//! the person "me" of the module person (the service does not start without it), and the provider is asked per request as the person
//! of the request (`LocalGroups::as_actor`), never through an actor shared between requests. The data lives in
//! `$XDG_DATA_HOME/freesynergy/modules/group/`, the socket is `group.sock`.
//!
//! A program that links the module in gets it through `maker()` (feature `maker`) and [`build`]; asking the module `person`
//! for the owner and for names is the work of the service binary (feature `service`).
//!
//! Pattern: Facade – this file only declares modules and re-exports.

#![deny(missing_docs)]
#![warn(clippy::pedantic)]
// The generated `Server` trait is async for every method, also those that never wait.
#![allow(clippy::unused_async_trait_impl)]

mod args;
mod build;
mod catalog_file;
mod commands;
mod core;
mod describe;
mod errors;
mod forms;
mod handler;
#[cfg(feature = "maker")]
mod maker;
mod member_cmds;
mod no_people;
mod no_roles;
mod pages;
#[cfg(feature = "service")]
mod person_facts;
#[cfg(feature = "service")]
mod person_names;
#[cfg(feature = "service")]
mod person_owner;
#[cfg(feature = "service")]
mod person_place;
mod read_cmds;
mod reads;
mod rows;
mod rules;
mod serve;
mod service;
mod wait_me;
mod write_args;

pub use args::{GET_ARGS, LIST_ARGS, MEMBER_LIST_ARGS, SEARCH_ARGS, record_id};
pub use build::{build, build_over};
pub use catalog_file::{read_type_catalog, type_catalog_bytes, type_registry};
pub use core::GroupCore;
pub use describe::{GROUP, GroupType, MEMBERSHIP, MembershipType, PROGRAM as TYPE_PROGRAM};
pub use errors::refusal_of;
pub use forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_LIST, COMMAND_MEMBER_ADD,
    COMMAND_MEMBER_LIST, COMMAND_MEMBER_REMOVE, COMMAND_MEMBER_ROLE, COMMAND_RESTORE,
    COMMAND_SEARCH, COMMAND_UPDATE, FORM_RECORD, FORM_ROWS, LEVEL, MAY_GROUP, MAY_MEMBER, MAY_SET,
    MAY_TRASHED, PAGE_MAX, PROVIDER, SCOPE_GROUPS, SCOPE_MEMBERS,
};
#[cfg(feature = "maker")]
pub use maker::{GroupMaker, maker};
#[cfg(feature = "service")]
#[cfg(feature = "service")]
pub use person_facts::{COMMAND_FACTS, Fact, Facts, PersonFactsClient};
#[cfg(feature = "service")]
pub use person_names::{PersonNames, person_names};
#[cfg(feature = "service")]
pub use person_owner::person_owner;
#[cfg(feature = "service")]
pub use person_place::{PLACE_SETTING, PersonPlace};
pub use rows::{STATE_TRASH, group_row, group_whole, member_row, role_word};
pub use rules::{GroupRules, NO_CONNECTION, NOT_A_PERSON, NOT_THE_OWNER};
pub use serve::{
    PROGRAM, SAMPLE_PROGRAM, serve_command, serve_waiting, serve_with, socket_program,
};
pub use service::GroupService;
pub use wait_me::{OWNER_RETRY_EVERY, OWNER_RETRY_FOR, no_me_message, wait_for_owner};
pub use write_args::{
    CREATE_ARGS, DELETE_ARGS, MEMBER_ADD_ARGS, MEMBER_REMOVE_ARGS, MEMBER_ROLE_ARGS, RESTORE_ARGS,
    UPDATE_ARGS,
};
