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
mod contract;
mod core;
mod describe;
mod describe_effective;
mod describe_invitation;
mod describe_nesting;
mod describe_request;
mod errors;
mod facts_carrier;
mod facts_client;
mod forms;
mod handler;
mod invite_cmds;
mod invite_reads;
mod invitee;
#[cfg(feature = "maker")]
mod maker;
#[cfg(feature = "maker")]
mod maker_socket;
mod member_cmds;
mod nest_args;
mod nest_cmds;
mod nest_reads;
mod nest_rows;
mod no_people;
mod no_roles;
mod pages;
mod person_names;
mod person_names_wire;
#[cfg(feature = "service")]
mod person_owner;
#[cfg(feature = "service")]
mod person_place;
mod person_route;
mod read_cmds;
mod reads;
mod route_linked;
#[cfg(feature = "service")]
mod route_names;
#[cfg(feature = "service")]
mod route_socket;
mod rows;
mod rules;
mod scope;
mod serve;
mod service;
mod shower;
mod wait_me;
mod write_args;

pub use args::{GET_ARGS, LIST_ARGS, MEMBER_LIST_ARGS, SEARCH_ARGS, record_id};
pub use build::{build, build_over};
pub use catalog_file::{read_type_catalog, type_catalog_bytes, type_registry};
pub use contract::GroupContract;
pub use core::GroupCore;
pub use describe::{GROUP, GroupType, MEMBERSHIP, MembershipType, PROGRAM as TYPE_PROGRAM};
pub use describe_effective::{EFFECTIVE_MEMBER, EffectiveMemberType};
pub use describe_invitation::{INVITATION, InvitationType};
pub use describe_nesting::{NESTING, NestingType};
pub use describe_request::{NESTING_REQUEST, NestingRequestType};
pub use errors::refusal_of;
pub use facts_carrier::{decode as decode_facts, encode as encode_facts};
pub use facts_client::{COMMAND_FACTS, PersonFactsClient};
pub use forms::{
    COMMAND_CREATE, COMMAND_DELETE, COMMAND_GET, COMMAND_GROUP_ANCESTORS,
    COMMAND_GROUP_DESCENDANTS, COMMAND_INVITATION_ANSWER, COMMAND_INVITATION_LIST,
    COMMAND_INVITATION_MINE, COMMAND_INVITATION_REVOKE, COMMAND_INVITATION_SEND, COMMAND_LIST,
    COMMAND_MEMBER_ADD, COMMAND_MEMBER_EFFECTIVE, COMMAND_MEMBER_LIST, COMMAND_MEMBER_REMOVE,
    COMMAND_MEMBER_ROLE, COMMAND_NESTING_ANSWER, COMMAND_NESTING_EFFECT, COMMAND_NESTING_LIST,
    COMMAND_NESTING_MODE, COMMAND_NESTING_REMOVE, COMMAND_NESTING_REQUEST,
    COMMAND_NESTING_REQUESTS, COMMAND_NESTING_WITHDRAW, COMMAND_RESTORE, COMMAND_SEARCH,
    COMMAND_UPDATE, FORM_RECORD, FORM_ROWS, LEVEL, MAY_GROUP, MAY_MEMBER, MAY_MEMBERS_PAGE,
    MAY_SET, MAY_TRASHED, PAGE_MAX, PROVIDER, SCOPE_ANCESTORS, SCOPE_DESCENDANTS, SCOPE_EFFECTIVE,
    SCOPE_GROUPS, SCOPE_INVITATIONS, SCOPE_INVITATIONS_MINE, SCOPE_MEMBERS, SCOPE_NESTING_REQUESTS,
    SCOPE_NESTINGS,
};
#[cfg(feature = "maker")]
pub use maker::{GroupMaker, maker};
#[cfg(all(feature = "maker", feature = "service"))]
pub use maker_socket::{made_without_link, socket_ports};
pub use nest_args::{
    GROUP_TREE_ARGS, INVITATION_ANSWER_ARGS, INVITATION_ANSWERS, INVITATION_LIST_ARGS,
    INVITATION_MINE_ARGS, INVITATION_REVOKE_ARGS, INVITATION_SEND_ARGS, MEMBER_EFFECTIVE_ARGS,
    NESTING_ANSWER_ARGS, NESTING_EFFECT_ARGS, NESTING_LIST_ARGS, NESTING_MODE_ARGS,
    NESTING_REMOVE_ARGS, NESTING_REQUEST_ARGS, NESTING_REQUESTS_ARGS, NESTING_WITHDRAW_ARGS,
    REQUEST_ANSWERS,
};
pub use nest_rows::{
    INVITATION_STATES, MODE_WORDS, ORIGIN_WORDS, REQUEST_STATES, effective_row, invitation_row,
    mode_word, nesting_row, request_row,
};
pub use person_names::PersonNames;
pub use person_names_wire::{
    COMMAND_NAMES_FIND, COMMAND_NAMES_GET, DisplayName, PageCursor, PersonName, PersonNamesAnswer,
    PersonNamesPage,
};
#[cfg(feature = "service")]
pub use person_owner::person_owner;
#[cfg(feature = "service")]
pub use person_place::{PLACE_SETTING, PersonPlace};
pub use person_route::{PersonRoute, RouteDown};
pub use route_linked::LinkedRoute;
#[cfg(feature = "service")]
pub use route_names::NamesRoute;
#[cfg(feature = "service")]
pub use route_socket::SocketRoute;
pub use rows::{STATE_TRASH, group_row, group_whole, member_row, role_word};
pub use rules::{GroupRules, NO_CONNECTION, NO_RULE, NOT_A_PERSON, NOT_THE_OWNER};
pub use serve::{
    PROGRAM, SAMPLE_PROGRAM, serve_command, serve_waiting, serve_with, socket_program,
};
pub use service::GroupService;
pub use wait_me::{OWNER_RETRY_EVERY, OWNER_RETRY_FOR, no_me_message, wait_for_owner};
pub use write_args::{
    CREATE_ARGS, DELETE_ARGS, MEMBER_ADD_ARGS, MEMBER_REMOVE_ARGS, MEMBER_ROLE_ARGS, RESTORE_ARGS,
    UPDATE_ARGS,
};
