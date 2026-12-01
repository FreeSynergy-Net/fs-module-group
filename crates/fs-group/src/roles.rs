//! The roles a membership may carry in stage 1: none (a plain member), `member`, `manager` (and `owner` only as the first
//! owner `create` writes, never through `add_member`).
//!
//! Pattern: Specification (one small pure check of a role against the words of the stage). There is no role book yet (it
//! belongs to the module person), so the stage knows exactly these words; a role of the book is a later, wider rule.

use fs_group_directory::groups::shared::{BasicValue, Reference, TypeProblem};
use fs_group_directory::groups::{
    Error, Field, FieldProblem, ProblemKind, ROLE_BASE, Result, RoleRef, role_manager,
    role_operator, role_owner,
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
            .map_err(|_| Error::Storage(fs_group_directory::groups::StorageKind::Corrupt))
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
