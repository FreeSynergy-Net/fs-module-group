//! The commands on the members: `group.member.list`, `group.member.add`, `group.member.role`, `group.member.remove`.
//!
//! Pattern: Command (one handler object per command, `handler.rs`) over the trait `GroupMemberships` – as `commands.rs`. Adding
//! names a group and a person (`me` or her reference) and a role (`member`, `manager`; never the owner); changing the role and
//! leaving name the membership (the record of a row of the members). The contract wants the revision of the row, so the row is
//! looked up first: in the group the call names, else in the groups the asker can see. Leaving is the row with `until` set; it
//! stays as a former member.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_group_directory::groups::shared::ObjectId;
use fs_group_directory::groups::{
    GroupMemberships, GroupQuery, GroupRecords, MemberFilter, Membership, ParentFilter,
};
use fs_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::Keyed;

use crate::args::{MEMBER_LIST_ARGS, bad, collect, filter_of, id_of, limit_of};
use crate::commands::done;
use crate::core::GroupCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{
    COMMAND_MEMBER_ADD, COMMAND_MEMBER_LIST, COMMAND_MEMBER_REMOVE, COMMAND_MEMBER_ROLE, PAGE_MAX,
    refuse,
};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::reads::{MemberReading, counted};
use crate::write_args::{
    MEMBER_ADD_ARGS, MEMBER_REMOVE_ARGS, MEMBER_ROLE_ARGS, group_needed, group_of, person_of,
    role_of,
};

/// `group.member.list`: a page of the members of a group by filter.
pub(crate) struct MemberList;

impl Keyed for MemberList {
    fn key(&self) -> &str {
        COMMAND_MEMBER_LIST
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for MemberList {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &MEMBER_LIST_ARGS)?;
            no_expect(c)?;
            let group = got
                .get("group")
                .or(c.record.as_ref())
                .filter(|g| !g.is_empty())
                .ok_or_else(|| bad("group", "is missing"))?;
            let reading = MemberReading {
                group: id_of(group).ok_or_else(|| bad("group", "is no group id (urn:uuid:...)"))?,
                filter: filter_of(got.get("filter").map(String::as_str))?,
            };
            let limit = limit_of(got.get("limit"))? as usize;
            let cursor = got.get("cursor").map_or("", String::as_str);
            let (items, next) =
                GroupCore::member_rows(&*unit.provider, &reading, cursor, limit).await?;
            let mut done = Applied::default();
            done.record = reading.scope();
            done.text = counted("member-list", items.len(), next.is_some());
            Ok(done)
        })
    }
}

/// `group.member.add`: a person joins the group (`me`, or the reference of a profile); the answer is the new membership.
pub(crate) struct MemberAdd;

impl Keyed for MemberAdd {
    fn key(&self) -> &str {
        COMMAND_MEMBER_ADD
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for MemberAdd {
    fn run<'a>(&'a self, unit: &'a Unit<G>, cx: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &MEMBER_ADD_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let provider = &*unit.provider;
            let group = group_needed(
                provider,
                c.record.as_deref(),
                got.get("group"),
                "group",
                false,
            )
            .await?;
            let person = person_of(cx, got.get("person").map(String::as_str))?;
            let role = role_of(got.get("role").map(String::as_str))?;
            let made = provider
                .add_member(group, &person, role.as_ref())
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "member-added"))
        })
    }
}

/// `group.member.role`: the role of a member is `member` or `manager`.
pub(crate) struct MemberRole;

impl Keyed for MemberRole {
    fn key(&self) -> &str {
        COMMAND_MEMBER_ROLE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for MemberRole {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &MEMBER_ROLE_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let role = role_of(got.get("role").map(String::as_str))?;
            let provider = &*unit.provider;
            let old = membership(provider, c, &got).await?;
            let made = provider
                .set_role(old.id, old.revision, role.as_ref())
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "member-role-set"))
        })
    }
}

/// `group.member.remove`: the member leaves (the row stays as a former member).
pub(crate) struct MemberRemove;

impl Keyed for MemberRemove {
    fn key(&self) -> &str {
        COMMAND_MEMBER_REMOVE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for MemberRemove {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &MEMBER_REMOVE_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let provider = &*unit.provider;
            let old = membership(provider, c, &got).await?;
            provider
                .remove_member(old.id, old.revision)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(old.id, "member-removed"))
        })
    }
}

/// The current membership the record or the argument `membership` names.
async fn membership<G: GroupRecords + GroupMemberships + 'static>(
    provider: &G,
    c: &Invocation,
    got: &BTreeMap<String, String>,
) -> Result<Membership, Refusal> {
    let text = got
        .get("membership")
        .map(String::as_str)
        .or(c.record.as_deref())
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| bad("membership", "is missing (or the record)"))?;
    let id = id_of(text).ok_or_else(|| bad("membership", "is no membership id (urn:uuid:...)"))?;
    let group = group_of(provider, None, got.get("group"), false).await?;
    find(provider, group, id).await?.ok_or_else(|| {
        refuse(
            "unknown-record",
            404,
            "no such membership (or it is not current)",
        )
    })
}

/// The current row `id`: in `group`, or else in every group the asker can see.
async fn find<G: GroupRecords + GroupMemberships + 'static>(
    provider: &G,
    group: Option<ObjectId>,
    id: ObjectId,
) -> Result<Option<Membership>, Refusal> {
    let groups = match group {
        Some(g) => vec![g],
        None => all_groups(provider).await?,
    };
    for g in &groups {
        let mut after = None;
        loop {
            let page = match provider
                .members(*g, MemberFilter::Current, after.as_ref(), PAGE_MAX as usize)
                .await
            {
                Ok(page) => page,
                Err(e) if group.is_some() => return Err(refusal_of(&e)),
                Err(_) => break,
            };
            if let Some(m) = page.items.into_iter().find(|m| m.id == id) {
                return Ok(Some(m));
            }
            match page.next {
                Some(n) => after = Some(n),
                None => break,
            }
        }
    }
    Ok(None)
}

async fn all_groups<G: GroupRecords>(provider: &G) -> Result<Vec<ObjectId>, Refusal> {
    let query = GroupQuery {
        text: String::new(),
        parent: ParentFilter::Any,
        member: None,
        include_deleted: false,
    };
    let (mut after, mut ids) = (None, Vec::new());
    loop {
        let page = provider
            .list(&query, after.as_ref(), PAGE_MAX as usize)
            .await
            .map_err(|e| refusal_of(&e))?;
        ids.extend(page.items.iter().map(|g| g.id));
        match page.next {
            Some(n) => after = Some(n),
            None => return Ok(ids),
        }
    }
}
