//! The conformance fixture of `LocalGroups`: stage 4 carries `GroupRecords`, `GroupMemberships`, `GroupNestings`, `GroupRights` and `GroupLog` always, and `GroupInvitations` when asked.
//!
//! Pattern: Test fixture / Strategy (the rules of the contract are written once; this says how a person is made, who asks
//! and how the clock moves for `LocalGroups`). People are made in a `FakePeople` book that is the people port of the provider.

use std::sync::atomic::Ordering;

use async_trait::async_trait;
use fs_group_directory::conformance::{ConformanceFixture, Kind};
use fs_group_directory::groups::shared::PersonRef;
use fs_group_directory::groups::{
    GroupInvitations, GroupLog, GroupMemberships, GroupNestings, GroupRecords, GroupRights,
    RoleRef, role_manager,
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
    /// Offered only when the test asks (`Fx::with_invitations`): the whole run withholds it, because the rule `hidden` needs every part.
    fn invitations(&self) -> Option<&dyn GroupInvitations> {
        self.0
            .invitations
            .then_some(&self.0.groups as &dyn GroupInvitations)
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
    /// A role without `Manage` (`member`) and one with it (`manager`): the two roles of stage 1.
    async fn roles(&self) -> Option<(RoleRef, RoleRef)> {
        Some((fs_group::roles::role_member(), role_manager()))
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
