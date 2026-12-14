//! The roles a membership may carry in stage 1: none (a plain member), `member`, `manager` (and `owner` only as the first
//! owner `create` writes, never through `add_member`).
//!
//! Pattern: Specification (one small pure check of a role against the words of the stage) + Adapter (the consumed port `RoleBook`
//! of the module person says which other roles exist and which of them are admin roles; this stage knows only these words itself).

use std::collections::BTreeSet;

use fs_kernel_group_directory::groups::shared::{BasicValue, Reference, TypeProblem};
use fs_kernel_group_directory::groups::{
    Error, Field, FieldProblem, ProblemKind, ROLE_BASE, Result, RoleBook, RoleRef, Unreachable,
    role_manager, role_operator, role_owner,
};

/// The role `member`: the same IRI scheme as `owner` and `manager` (`…/roles/member`), flat, `org:Role`.
///
/// # Panics
/// Never: the constant base and the word make a valid reference.
#[must_use]
pub fn role_member() -> RoleRef {
    RoleRef(Reference::parse(&format!("{ROLE_BASE}member")).expect("a role IRI is a reference"))
}

/// Whether the role gives `Manage` (owner and manager).
#[must_use]
pub fn manages(role: Option<&RoleRef>) -> bool {
    role.is_some_and(|r| *r == role_owner() || *r == role_manager())
}

/// What the stored text of a role says (`None` = plain member).
pub fn of_text(text: Option<String>) -> Result<Option<RoleRef>> {
    text.map(|t| {
        Reference::parse(&t)
            .map(RoleRef)
            .map_err(|_| Error::Storage(fs_kernel_group_directory::groups::StorageKind::Corrupt))
    })
    .transpose()
}

/// The stored text of a role.
#[must_use]
pub fn text_of(role: Option<&RoleRef>) -> Option<String> {
    role.map(|r| r.0.canonical())
}

/// What giving `role` through `add_member` or `set_role` needs.
///
/// # Errors
/// `Invalid(Role)` for a role this stage does not know.
pub fn grantable(role: Option<&RoleRef>) -> std::result::Result<Grant, Error> {
    match role {
        None => Ok(Grant::Plain),
        Some(r) if *r == role_member() => Ok(Grant::Plain),
        Some(r) if *r == role_manager() => Ok(Grant::NeedsManage),
        Some(r) if *r == role_owner() || *r == role_operator() => Ok(Grant::Never),
        Some(_) => Err(Error::Invalid(vec![FieldProblem {
            field: Field::Role,
            problem: ProblemKind::BadReference(TypeProblem::NotInList),
        }])),
    }
}

/// What giving a role needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grant {
    /// Anybody who may add members may give it.
    Plain,
    /// The asker must hold `Manage`.
    NeedsManage,
    /// Never over a member path (owner, operator).
    Never,
}

/// What giving `role` needs: the words of the stage as [`grantable`] says, else any role the role book knows (a plain grant).
///
/// # Errors
/// `Invalid(Role)` for a role neither the stage nor the book knows; `Unavailable(People)` when the book cannot answer.
pub async fn grantable_in(book: &dyn RoleBook, role: Option<&RoleRef>) -> Result<Grant> {
    let stage = grantable(role);
    let Some(r) = role.filter(|_| stage.is_err()) else {
        return stage;
    };
    match book.role(r).await {
        Ok(Some(_)) => Ok(Grant::Plain),
        Ok(None) => stage,
        Err(_) => Err(Error::Unavailable(Unreachable::People)),
    }
}

/// The stored texts of the roles the book names as admin roles (the stage words are admin roles only when the book says so).
///
/// # Errors
/// `Unavailable(People)` when the book cannot answer.
pub async fn admin_texts(book: &dyn RoleBook) -> Result<BTreeSet<String>> {
    let all = book
        .roles()
        .await
        .map_err(|_| Error::Unavailable(Unreachable::People))?;
    Ok(all
        .into_iter()
        .filter(|r| r.admin)
        .map(|r| r.role.0.canonical())
        .collect())
}
