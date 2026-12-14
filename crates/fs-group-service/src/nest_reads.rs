//! The scopes of the edges between groups: `nestings`, `nesting-requests`, `ancestors`, `descendants`, and the members of a group
//! with the inherited ones, `effective`.
//!
//! Pattern: Query Object (one [`Reading`] each, `scope.rs`) over the traits `GroupNestings` and `GroupMemberships`. What the asker may
//! not see is already cut away by the contract (a group she may not know of is `NotFound`; the lists name only what she may read);
//! these objects add nothing and hide nothing.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::shared::{ObjectId, Place};

use fs_kernel_interfaces::module::Refusal;
use fs_kernel_registry::Keyed;

use crate::contract::GroupContract;
use crate::errors::refusal_of;
use crate::forms::{SCOPE_DESCENDANTS, SCOPE_EFFECTIVE, SCOPE_NESTING_REQUESTS, SCOPE_NESTINGS};
use crate::nest_args::{
    GROUP_TREE_ARGS, MEMBER_EFFECTIVE_ARGS, NESTING_LIST_ARGS, NESTING_REQUESTS_ARGS, direction_of,
    side_of,
};
use crate::nest_rows::{effective_row, nesting_row, request_row, tree_row};
use crate::scope::{Env, Found, Reading, Rows, group_part, made, paged, parts};

/// The scope text for a reading about one group and the extra parts that are given.
fn scope_of(head: &str, got: &BTreeMap<String, String>, extra: &[&str]) -> Result<String, Refusal> {
    group_part(got)?;
    let mut pairs = vec![("group", got.get("group").map(String::as_str))];
    pairs.extend(extra.iter().map(|k| (*k, got.get(*k).map(String::as_str))));
    Ok(made(head, &pairs))
}

/// The group of a scope that names one and the extra parts.
fn group_in(
    scope: &str,
    head: &str,
    extra: &[&str],
) -> Result<(ObjectId, BTreeMap<String, String>), Refusal> {
    let mut allowed = vec!["group"];
    allowed.extend(extra);
    let got = parts(scope, head, &allowed)?;
    Ok((group_part(&got)?, got))
}

/// `nestings?group=..&side=..`: the confirmed edges of a group on one side.
pub(crate) struct Nestings;

impl Keyed for Nestings {
    fn key(&self) -> &str {
        SCOPE_NESTINGS
    }
}

impl<G: GroupContract> Reading<G> for Nestings {
    fn args(&self) -> &'static [&'static str] {
        &NESTING_LIST_ARGS
    }

    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal> {
        side_of(got)?;
        scope_of(SCOPE_NESTINGS, got, &["side"])
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            let (group, got) = group_in(scope, SCOPE_NESTINGS, &["side"])?;
            let all = env
                .provider
                .nestings(group, side_of(&got)?)
                .await
                .map_err(|e| refusal_of(&e))?;
            paged(all, cursor, size, |n| nesting_row(&n))
        })
    }
}

/// `nesting-requests?group=..&direction=..`: the open requests a group is part of, the oldest first.
pub(crate) struct NestingRequests;

impl Keyed for NestingRequests {
    fn key(&self) -> &str {
        SCOPE_NESTING_REQUESTS
    }
}

impl<G: GroupContract> Reading<G> for NestingRequests {
    fn args(&self) -> &'static [&'static str] {
        &NESTING_REQUESTS_ARGS
    }

    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal> {
        direction_of(got)?;
        scope_of(SCOPE_NESTING_REQUESTS, got, &["direction"])
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            let (group, got) = group_in(scope, SCOPE_NESTING_REQUESTS, &["direction"])?;
            let all = env
                .provider
                .nesting_requests(group, direction_of(&got)?)
                .await
                .map_err(|e| refusal_of(&e))?;
            paged(all, cursor, size, |r| request_row(&r))
        })
    }
}

/// `ancestors?group=..` and `descendants?group=..`: the groups above or below, every group once, never the group itself.
pub(crate) struct Tree {
    /// The scope head: `ancestors` or `descendants`.
    pub head: &'static str,
}

impl Keyed for Tree {
    fn key(&self) -> &str {
        self.head
    }
}

impl<G: GroupContract> Reading<G> for Tree {
    fn args(&self) -> &'static [&'static str] {
        &GROUP_TREE_ARGS
    }

    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal> {
        scope_of(self.head, got, &[])
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            let (group, _) = group_in(scope, self.head, &[])?;
            let ids = if self.head == SCOPE_DESCENDANTS {
                env.provider.descendants(group).await
            } else {
                env.provider.ancestors(group).await
            }
            .map_err(|e| refusal_of(&e))?;
            let mut groups = Vec::new();
            for id in ids {
                // a group that is gone or may not be read in the meantime is left out, never guessed
                if let Ok(Some(g)) = env.provider.get(id).await {
                    groups.push(g);
                }
            }
            paged(groups, cursor, size, |g| tree_row(&g))
        })
    }
}

/// `effective?group=..`: the direct and the inherited members of a group, each person once.
pub(crate) struct Effective;

impl Keyed for Effective {
    fn key(&self) -> &str {
        SCOPE_EFFECTIVE
    }
}

impl<G: GroupContract> Reading<G> for Effective {
    fn args(&self) -> &'static [&'static str] {
        &MEMBER_EFFECTIVE_ARGS
    }

    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal> {
        scope_of(SCOPE_EFFECTIVE, got, &[])
    }

    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a> {
        Box::pin(async move {
            let (group, _) = group_in(scope, SCOPE_EFFECTIVE, &[])?;
            let after = (!cursor.is_empty()).then(|| Place(cursor.to_owned()));
            let page = env
                .provider
                .effective_members(group, after.as_ref(), size)
                .await
                .map_err(|e| refusal_of(&e))?;
            let mut rows = Vec::new();
            for m in &page.items {
                let shown = env.shower.shown(&m.person).await;
                rows.push(effective_row(m, shown.as_deref()));
            }
            Ok(Found {
                rows,
                next: page.next.map(|n| n.0),
            })
        })
    }
}
