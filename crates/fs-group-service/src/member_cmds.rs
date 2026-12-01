//! The write commands on the members: `group.member.add`, `group.member.role`, `group.member.remove`.
//!
//! Pattern: Command (one method per command over the trait `GroupMemberships`) – as `commands.rs`. Adding names a group and a
//! person (`me` or her reference) and a role (`member`, `manager`; never the owner); changing the role and leaving name the
//! membership (the record of a row of the members). The contract wants the revision of the row, so the row is looked up first:
//! in the group the call names, else in the groups the asker can see. Leaving is the row with `until` set; it stays as a former member.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_group_directory::groups::shared::ObjectId;
use fs_group_directory::groups::{
    GroupMemberships, GroupQuery, GroupRecords, MemberFilter, Membership, ParentFilter,
};
use fs_interfaces::module::{Applied, Context, Invocation, Refusal};

use crate::args::{bad, collect, id_of};
use crate::commands::done;
use crate::core::GroupCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{PAGE_MAX, refuse};
use crate::write_args::{
    MEMBER_ADD_ARGS, MEMBER_REMOVE_ARGS, MEMBER_ROLE_ARGS, group_needed, group_of, person_of,
    role_of,
};

impl<G: GroupRecords + GroupMemberships + 'static> GroupCore<G> {
    /// `group.member.add`: a person joins the group (`me`, or the reference of a profile); the answer is the new membership.
    pub(crate) async fn member_add(
        &self,
        provider: &G,
        cx: &Context,
        c: &Invocation,
    ) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &MEMBER_ADD_ARGS)?;
        no_expect(c)?;
        self.writable()?;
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
    }

    /// `group.member.role`: the role of a member is `member` or `manager`.
    pub(crate) async fn member_role(
        &self,
        provider: &G,
        c: &Invocation,
    ) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &MEMBER_ROLE_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let role = role_of(got.get("role").map(String::as_str))?;
        let old = Self::membership(provider, c, &got).await?;
        let made = provider
            .set_role(old.id, old.revision, role.as_ref())
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(done(made.id, "member-role-set"))
    }

    /// `group.member.remove`: the member leaves (the row stays as a former member).
    pub(crate) async fn member_remove(
        &self,
        provider: &G,
        c: &Invocation,
    ) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &MEMBER_REMOVE_ARGS)?;
        no_expect(c)?;
        self.writable()?;
        let old = Self::membership(provider, c, &got).await?;
        provider
            .remove_member(old.id, old.revision)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok(done(old.id, "member-removed"))
    }

    /// The current membership the record or the argument `membership` names.
    async fn membership(
        provider: &G,
        c: &Invocation,
        got: &std::collections::BTreeMap<String, String>,
    ) -> Result<Membership, Refusal> {
        let text = got
            .get("membership")
            .map(String::as_str)
            .or(c.record.as_deref())
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| bad("membership", "is missing (or the record)"))?;
        let id =
            id_of(text).ok_or_else(|| bad("membership", "is no membership id (urn:uuid:...)"))?;
        let group = group_of(provider, None, got.get("group"), false).await?;
        Self::find(provider, group, id).await?.ok_or_else(|| {
            refuse(
                "unknown-record",
                404,
                "no such membership (or it is not current)",
            )
        })
    }

    /// The current row `id`: in `group`, or else in every group the asker can see.
    async fn find(
        provider: &G,
        group: Option<ObjectId>,
        id: ObjectId,
    ) -> Result<Option<Membership>, Refusal> {
        let groups = match group {
            Some(g) => vec![g],
            None => Self::all_groups(provider).await?,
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

    async fn all_groups(provider: &G) -> Result<Vec<ObjectId>, Refusal> {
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
}
