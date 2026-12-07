//! What the read commands (`read_cmds.rs`, `group.member.list` in `member_cmds.rs`) and `page` share: the filters, the scopes that
//! name them, and the one reader of a page of rows.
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
use fs_interfaces::module::Refusal;

use crate::args::{bad, filter_of, id_of, record_id, trash_of};
use crate::core::GroupCore;
use crate::errors::refusal_of;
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
pub(crate) fn counted(word: &str, n: usize, more: bool) -> String {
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
}
