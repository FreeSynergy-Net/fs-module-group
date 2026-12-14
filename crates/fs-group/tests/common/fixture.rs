//! The conformance fixture of `LocalGroups`: stage 4 carries `GroupRecords`, `GroupMemberships`, `GroupNestings`, `GroupRights` and `GroupLog` always, and `GroupInvitations` when asked.
//!
//! Pattern: Test fixture / Strategy (the rules of the contract are written once; this says how a person is made, who asks
//! and how the clock moves for `LocalGroups`). People are made in a `FakePeople` book that is the people port of the provider.

use std::sync::atomic::Ordering;

use async_trait::async_trait;
use fs_kernel_group_directory::conformance::{ConformanceFixture, Kind};
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{
    GroupInvitations, GroupLog, GroupMemberships, GroupNestings, GroupRecords, GroupRights, RoleRef,
};

use super::Fx;

/// `LocalGroups` as the provider under test.
pub struct Local(pub Fx);

#[async_trait]
impl ConformanceFixture for Local {
    fn records(&self) -> Option<&dyn GroupRecords> {
        Some(&self.0.groups)
    }
    fn memberships(&self) -> Option<&dyn GroupMemberships> {
        Some(&self.0.groups)
    }
    fn nestings(&self) -> Option<&dyn GroupNestings> {
        Some(&self.0.groups)
    }
    fn invitations(&self) -> Option<&dyn GroupInvitations> {
        Some(&self.0.groups)
    }
    fn rights(&self) -> Option<&dyn GroupRights> {
        Some(&self.0.groups)
    }
    fn log(&self) -> Option<&dyn GroupLog> {
        Some(&self.0.groups)
    }
    async fn person(&self, kind: Kind) -> Option<PersonRef> {
        let p = &self.0.people;
        Some(match kind {
            Kind::Human => p.human("Zzconf Human"),
            Kind::Agent => p.agent("Zzconf Agent"),
            Kind::Unknown => p.unknown("Zzconf Unknown"),
        })
    }
    /// A plain role and an admin role, both from the role book of the fixture (data, as the module person will serve them).
    async fn roles(&self) -> Option<(RoleRef, RoleRef)> {
        Some(self.0.roles.clone())
    }
    async fn me(&self) -> Option<PersonRef> {
        Some(self.0.me.clone())
    }
    async fn act_as(&self, who: &PersonRef) -> bool {
        self.0.groups.act_as(who.clone());
        true
    }
    async fn advance_clock(&self, millis: i64) -> bool {
        self.0.now.fetch_add(millis, Ordering::SeqCst);
        true
    }
}
