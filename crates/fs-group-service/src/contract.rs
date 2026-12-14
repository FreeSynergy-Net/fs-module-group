//! The whole contract the commands of the module run over: records, memberships, nestings and invitations.
//!
//! Pattern: Role Interface (aggregate) – `GroupContract` is the four traits of the contract `groups` the service serves
//! (`GroupRecords`, `GroupMemberships`, `GroupNestings`, `GroupInvitations`) as ONE bound, so a command asks for the contract and
//! not for a list of traits. Every provider that implements the four is one (blanket impl): `LocalGroups` and the sample data
//! `FakeGroups`. Deviation: none.

use fs_kernel_group_directory::groups::{
    GroupInvitations, GroupMemberships, GroupNestings, GroupRecords,
};

/// The contract of the module: the four traits in one bound.
pub trait GroupContract:
    GroupRecords + GroupMemberships + GroupNestings + GroupInvitations + 'static
{
}

impl<T> GroupContract for T where
    T: GroupRecords + GroupMemberships + GroupNestings + GroupInvitations + 'static
{
}
