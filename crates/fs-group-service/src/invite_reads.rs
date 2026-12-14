//! The scopes of the invitations: `invitations` (those of a group) and `invitations-mine` (the open ones for the asker).
//!
//! Pattern: Query Object (one [`Reading`] each, `scope.rs`) over the trait `GroupInvitations`. "An invitee sees only her own": the
//! contract's `my_invitations` answers for the asker alone, and the scope `invitations-mine` has no part that names another person;
//! the invitations of a group need `Read` on it (`NotFound` where the asker may not know of the group).

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_registry::Keyed;

use crate::contract::GroupContract;
use crate::errors::refusal_of;
use crate::forms::{SCOPE_INVITATIONS, SCOPE_INVITATIONS_MINE};
use crate::nest_args::{INVITATION_LIST_ARGS, INVITATION_MINE_ARGS};
use crate::nest_rows::invitation_row;
use crate::scope::{Env, Reading, Rows, group_part, made, paged, parts};

/// `invitations?group=..`: the invitations of a group, the newest first.
pub(crate) struct Invitations;

impl Keyed for Invitations {
    fn key(&self) -> &str {
        SCOPE_INVITATIONS
    }
}

impl<G: GroupContract> Reading<G> for Invitations {
    fn args(&self) -> &'static [&'static str] {
        &INVITATION_LIST_ARGS
    }

    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal> {
        group_part(got)?;
        Ok(made(
            SCOPE_INVITATIONS,
            &[("group", got.get("group").map(String::as_str))],
        ))
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            let got = parts(scope, SCOPE_INVITATIONS, &["group"])?;
            let all = env
                .provider
                .invitations(group_part(&got)?)
                .await
                .map_err(|e| refusal_of(&e))?;
            paged(all, cursor, size, |i| invitation_row(&i))
        })
    }
}

/// `invitations-mine`: the open invitations for the asker, the newest first. The scope names nobody.
pub(crate) struct Mine;

impl Keyed for Mine {
    fn key(&self) -> &str {
        SCOPE_INVITATIONS_MINE
    }
}

impl<G: GroupContract> Reading<G> for Mine {
    fn args(&self) -> &'static [&'static str] {
        &INVITATION_MINE_ARGS
    }

    fn scope(&self, _: &BTreeMap<String, String>) -> Result<String, Refusal> {
        Ok(SCOPE_INVITATIONS_MINE.to_owned())
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            parts(scope, SCOPE_INVITATIONS_MINE, &[])?;
            let all = env
                .provider
                .my_invitations()
                .await
                .map_err(|e| refusal_of(&e))?;
            paged(all, cursor, size, |i| invitation_row(&i))
        })
    }
}
