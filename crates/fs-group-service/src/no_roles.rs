//! The role book of the shipped service until the module person serves roles: it has none.
//!
//! Pattern: Null Object (`RoleBook`) - no role exists and no role is an admin role, so no group counts as an admin group and only
//! the words the group stage knows (`member`, `manager`, `owner`) are roles. REMOVE THIS when the module person serves the role book
//! (the card `NoRoles` in checklist/fs-module-group.md): the door then hands that book to `LocalGroups::open` instead.

use async_trait::async_trait;
use fs_kernel_group_directory::groups::{Result, RoleBook, RoleInfo, RoleRef};

/// The empty role book.
pub(crate) struct NoRoles;

#[async_trait]
impl RoleBook for NoRoles {
    async fn roles(&self) -> Result<Vec<RoleInfo>> {
        Ok(Vec::new())
    }
    async fn role(&self, _role: &RoleRef) -> Result<Option<RoleInfo>> {
        Ok(None)
    }
}
