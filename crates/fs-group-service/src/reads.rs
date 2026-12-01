//! The four read commands of the module: `group.get`, `group.list`, `group.search` and `group.member.list`, and the scopes they name.
//!
//! Pattern: Query Object – the filter (text, trash; or group and member filter) is ONE value, written as the scope of the form
//! `rows` (`groups?text=..&trash=only`, `members?group=..&filter=former`) and read back from it. A command checks the filter,
//! asks the contract (`get`, `list`, `members`) and answers with the record or the scope; the rows themselves and the paging come
//! from `page` with that scope, so there is one reader of the data, not two.
//! Deviation: `FormSource.invoke` answers `Applied` (a record and a short text), it carries no list; so a read command answers
//! the scope to open (`record`) and the count of the first page (`text`: `group-list:<n>[:more]`), as `event.search` does.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_group_directory::groups::shared::{ObjectId, Place};
use fs_group_directory::groups::{
    GroupMemberships, GroupQuery, GroupRecords, GroupSummary, MemberFilter, Membership,
    ParentFilter,
};
use fs_interfaces::module::{Applied, Invocation, Refusal};

use crate::args::{
    GET_ARGS, LIST_ARGS, MEMBER_LIST_ARGS, SEARCH_ARGS, bad, collect, filter_of, id_of, limit_of,
    record_id, target, trash_of,
};
use crate::core::GroupCore;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{SCOPE_GROUPS, SCOPE_MEMBERS, refuse};

/// What a read of the groups asks for: the text and the trash filter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GroupReading {
    pub text: Option<String>,
    pub trash: Option<String>,
}

fn unknown_part(head: &str, part: &str, parts: &str) -> Refusal {
    refuse(
        "unknown-scope",
        404,
        format!("the scope {head:?} has no part {part:?} ({parts})"),
    )
}

impl GroupReading {
    /// The filter a scope names: `groups`, or `groups?` and the pairs `text`, `trash` (`exclude`, `include`, `only`).
    pub fn of_scope(scope: &str) -> Result<Self, Refusal> {
        let (head, query) = scope.split_once('?').unwrap_or((scope, ""));
        if !(head.is_empty() || head == SCOPE_GROUPS) {
            return Err(refuse(
                "unknown-scope",
                404,
                format!("the groups have the scope {SCOPE_GROUPS:?}, not {head:?}"),
            ));
        }
        let mut r = Self::default();
        for (k, v) in form_urlencoded::parse(query.as_bytes()) {
            match &*k {
                "text" => r.text = Some(v.into_owned()),
                "trash" => r.trash = Some(v.into_owned()),
                other => return Err(unknown_part(head, other, "text, trash")),
            }
        }
        Ok(r)
    }

    /// The scope that names this filter (`groups` when it filters nothing).
    pub fn scope(&self) -> String {
        let mut q = form_urlencoded::Serializer::new(String::new());
        for (k, v) in [("text", &self.text), ("trash", &self.trash)] {
            if let Some(v) = v {
                q.append_pair(k, v);
            }
        }
        match q.finish() {
            q if q.is_empty() => SCOPE_GROUPS.to_owned(),
            q => format!("{SCOPE_GROUPS}?{q}"),
        }
    }

    /// The query of the contract, and whether only the trash is wanted (the contract can include it, not select it alone).
    pub fn query(&self) -> Result<(GroupQuery, bool), Refusal> {
        let (include_deleted, only) = trash_of(self.trash.as_deref())?;
        let text = self.text.as_deref().map_or("", str::trim).to_owned();
        let query = GroupQuery {
            text,
            parent: ParentFilter::Any,
            member: None,
            include_deleted,
        };
        Ok((query, only))
    }
}

/// What a read of the members asks for: the group and which members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MemberReading {
    pub group: ObjectId,
    pub filter: MemberFilter,
}

impl MemberReading {
    /// The filter a scope names: `members?group=<urn:uuid:..>` and optionally `filter` (`current`, `former`, `all`).
    pub fn of_scope(scope: &str) -> Result<Self, Refusal> {
        let (head, query) = scope.split_once('?').unwrap_or((scope, ""));
        if head != SCOPE_MEMBERS {
            return Err(refuse(
                "unknown-scope",
                404,
                format!("the members have the scope {SCOPE_MEMBERS:?}, not {head:?}"),
            ));
        }
        let (mut group, mut filter) = (None, None);
        for (k, v) in form_urlencoded::parse(query.as_bytes()) {
            match &*k {
                "group" => group = Some(v.into_owned()),
                "filter" => filter = Some(v.into_owned()),
                other => return Err(unknown_part(head, other, "group, filter")),
            }
        }
        let group = group
            .as_deref()
            .ok_or_else(|| bad("group", "is missing (members?group=urn:uuid:...)"))?;
        Ok(Self {
            group: id_of(group).ok_or_else(|| bad("group", "is no group id (urn:uuid:...)"))?,
            filter: filter_of(filter.as_deref())?,
        })
    }

    /// The scope that names this filter.
    pub fn scope(&self) -> String {
        let word = match self.filter {
            MemberFilter::Current => "current",
            MemberFilter::Former => "former",
            MemberFilter::All => "all",
        };
        let mut q = form_urlencoded::Serializer::new(String::new());
        q.append_pair("group", &record_id(self.group));
        q.append_pair("filter", word);
        format!("{SCOPE_MEMBERS}?{}", q.finish())
    }
}

/// `n` rows and `:more` when another page follows: the short answer of a list command.
fn counted(word: &str, n: usize, more: bool) -> String {
    format!("{word}:{n}{}", if more { ":more" } else { "" })
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCore<G> {
    /// One page of groups for `reading`, asked as `provider` (the trash-only filter cuts the page after the read).
    pub(crate) async fn group_rows(
        provider: &G,
        reading: &GroupReading,
        cursor: &str,
        size: usize,
    ) -> Result<(Vec<GroupSummary>, Option<Place>), Refusal> {
        let (query, only) = reading.query()?;
        let after = (!cursor.is_empty()).then(|| Place(cursor.to_owned()));
        let page = provider
            .list(&query, after.as_ref(), size)
            .await
            .map_err(|e| refusal_of(&e))?;
        let mut items = page.items;
        if only {
            items.retain(|g| g.restorable_until.is_some());
        }
        Ok((items, page.next))
    }

    /// One page of members for `reading`, asked as `provider`.
    pub(crate) async fn member_rows(
        provider: &G,
        reading: &MemberReading,
        cursor: &str,
        size: usize,
    ) -> Result<(Vec<Membership>, Option<Place>), Refusal> {
        let after = (!cursor.is_empty()).then(|| Place(cursor.to_owned()));
        let page = provider
            .members(reading.group, reading.filter, after.as_ref(), size)
            .await
            .map_err(|e| refusal_of(&e))?;
        Ok((page.items, page.next))
    }

    /// `group.get`: the group exists and may be read; the answer is its record (the whole record is `page` of `single-record`
    /// with the id as scope).
    pub(crate) async fn get(&self, provider: &G, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &GET_ARGS)?;
        no_expect(c)?;
        let id = target(c, got.get("id"))?
            .ok_or_else(|| refuse("bad-arguments", 400, "id: is missing (or the record)"))?;
        let found = provider.get(id).await.map_err(|e| refusal_of(&e))?;
        let found = found.ok_or_else(|| refuse("unknown-record", 404, "no such group"))?;
        let mut done = Applied::default();
        done.record = record_id(found.id);
        "group-found".clone_into(&mut done.text);
        Ok(done)
    }

    /// `group.list`: a page of the groups by trash filter.
    pub(crate) async fn list(&self, provider: &G, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &LIST_ARGS)?;
        let reading = GroupReading {
            text: None,
            trash: got.get("trash").cloned(),
        };
        self.read_groups(provider, c, &got, reading, "group-list")
            .await
    }

    /// `group.search`: a page of the groups whose name or kind holds the text, by trash filter.
    pub(crate) async fn search(&self, provider: &G, c: &Invocation) -> Result<Applied, Refusal> {
        let got = collect(&c.args, &SEARCH_ARGS)?;
        let text = got.get("text").map(|t| t.trim().to_owned());
        if text.as_deref().is_none_or(str::is_empty) {
            return Err(bad("text", "is missing or empty"));
        }
        let reading = GroupReading {
            text,
            trash: got.get("trash").cloned(),
        };
        self.read_groups(provider, c, &got, reading, "group-search")
            .await
    }

    async fn read_groups(
        &self,
        provider: &G,
        c: &Invocation,
        got: &std::collections::BTreeMap<String, String>,
        reading: GroupReading,
        word: &str,
    ) -> Result<Applied, Refusal> {
        no_expect(c)?;
        let limit = limit_of(got.get("limit"))? as usize;
        let cursor = got.get("cursor").map_or("", String::as_str);
        let (items, next) = Self::group_rows(provider, &reading, cursor, limit).await?;
        let mut done = Applied::default();
        done.record = reading.scope();
        done.text = counted(word, items.len(), next.is_some());
        Ok(done)
    }

    /// `group.member.list`: a page of the members of a group by filter.
    pub(crate) async fn member_list(
        &self,
        provider: &G,
        c: &Invocation,
    ) -> Result<Applied, Refusal> {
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
        let (items, next) = Self::member_rows(provider, &reading, cursor, limit).await?;
        let mut done = Applied::default();
        done.record = reading.scope();
        done.text = counted("member-list", items.len(), next.is_some());
        Ok(done)
    }
}
