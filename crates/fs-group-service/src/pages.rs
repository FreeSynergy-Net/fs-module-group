//! The pages of the module: the groups and the members as `rows`, one group as `single-record`.
//!
//! Pattern: Template Method (steps, the part this module owns) – one function per form, each reads through the contract and
//! projects (`rows.rs`); the check of rights stays in `Guarded` and the provider. The display name of a member is asked from the
//! port `PersonDirectory` when the row is made (one question per person, not stored); a person the port does not know shows her
//! reference, and a module with no way to the people shows no name.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_group_directory::groups::{GroupMemberships, GroupRecords, MemberFilter};
use fs_interfaces::module::{Page, PageQuery, RecordView, Refusal};

use crate::args::{id_of, limit_of};
use crate::core::GroupCore;
use crate::errors::refusal_of;
use crate::forms::{
    COMMAND_MEMBER_ADD, MAY_GROUP, MAY_MEMBER, MAY_SET, MAY_TRASHED, PAGE_MAX, SCOPE_GROUPS, refuse,
};
use crate::reads::{GroupReading, MemberReading};
use crate::rows::{STATE_TRASH, group_row, group_whole, member_row};

/// What a row of a group offers: a group in the trash only the way back, a living one the rest.
fn group_may(row: &RecordView) -> &'static [&'static str] {
    let trashed = row
        .values
        .iter()
        .any(|v| v.path == "state" && v.text == STATE_TRASH);
    if trashed { &MAY_TRASHED } else { &MAY_GROUP }
}

/// What a row of a member offers: a former member (a row with `until`) nothing.
fn member_may(row: &RecordView) -> &'static [&'static str] {
    if row.values.iter().any(|v| v.path == "until") {
        &[]
    } else {
        &MAY_MEMBER
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCore<G> {
    /// What the module offers: only what it serves, and nothing for the sample data (read only).
    fn offer(
        &self,
        page: &mut Page,
        set: &[&str],
        row: fn(&RecordView) -> &'static [&'static str],
    ) {
        if self.is_sample() {
            return;
        }
        let served = |keys: &[&str]| {
            keys.iter()
                .filter(|k| self.has_people() || **k != COMMAND_MEMBER_ADD)
                .map(|k| (*k).to_owned())
                .collect()
        };
        page.may = served(set);
        for r in &mut page.records {
            r.may = served(row(r));
        }
    }

    /// The form `rows@1.0.0` of the groups (`name`, `kind`, `members`, `state`).
    pub(crate) async fn groups_page(&self, provider: &G, q: &PageQuery) -> Result<Page, Refusal> {
        let head = q.scope.split_once('?').map_or(q.scope.as_str(), |(h, _)| h);
        if !(head.is_empty() || head == SCOPE_GROUPS) {
            return Err(refuse(
                "unknown-scope",
                404,
                format!(
                    "the rows of this module have the scopes \"groups\" and \"members\", not {:?}",
                    q.scope
                ),
            ));
        }
        let reading = GroupReading::of_scope(&q.scope)?;
        let (items, next) =
            Self::group_rows(provider, &reading, &q.cursor, limit_of_page(q.limit)).await?;
        let mut page = Page::default();
        page.records = items.iter().map(group_row).collect();
        page.next = next.map(|n| n.0).unwrap_or_default();
        self.offer(&mut page, &MAY_SET, group_may);
        Ok(page)
    }

    /// The form `rows@1.0.0` of the members of one group (`person`, `who`, `role`, `since`, `until`).
    pub(crate) async fn members_page(&self, provider: &G, q: &PageQuery) -> Result<Page, Refusal> {
        let reading = MemberReading::of_scope(&q.scope)?;
        let (items, next) =
            Self::member_rows(provider, &reading, &q.cursor, limit_of_page(q.limit)).await?;
        let mut page = Page::default();
        for m in &items {
            let shown = self.shown(&m.person).await;
            page.records.push(member_row(m, shown.as_deref()));
        }
        page.next = next.map(|n| n.0).unwrap_or_default();
        self.offer(&mut page, &[], member_may);
        Ok(page)
    }

    /// The form `single-record@1.2.0`: one group, scope = its id (`urn:uuid:..`).
    pub(crate) async fn record_page(&self, provider: &G, scope: &str) -> Result<Page, Refusal> {
        let Some(id) = id_of(scope) else {
            return Err(refuse(
                "unknown-scope",
                404,
                "the scope of a single group is its id (urn:uuid:...)",
            ));
        };
        let found = provider.get(id).await.map_err(|e| refusal_of(&e))?;
        let members = match &found {
            Some(g) => Self::count_members(provider, g.id).await,
            None => None,
        };
        let mut page = Page::default();
        page.records = found.iter().map(|g| group_whole(g, members)).collect();
        page.total = Some(u64::from(!page.records.is_empty()));
        self.offer(&mut page, &[], group_may);
        Ok(page)
    }

    /// The display name the person module says for `person`, or `None` (unknown, or the module does not answer: the row shows
    /// the reference). With no way to the people the name is empty: not shown, never the reference as a name.
    async fn shown(&self, person: &PersonRef) -> Option<String> {
        if !self.has_people() {
            return Some(String::new());
        }
        self.names
            .display(person)
            .await
            .ok()
            .flatten()
            .map(|(name, _)| name)
    }
}

fn limit_of_page(limit: u32) -> usize {
    let text = (limit != 0).then(|| limit.to_string());
    limit_of(text.as_ref()).unwrap_or(crate::forms::PAGE_MAX) as usize
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCore<G> {
    /// How many current members a group has: the pages of the contract added up (at most 100 pages of `PAGE_MAX`); `None` where the
    /// asker may not see the members or a page fails (the number is then left out, never guessed).
    async fn count_members(provider: &G, group: ObjectId) -> Option<u32> {
        let (mut after, mut sum) = (None, 0_usize);
        for _ in 0..100 {
            let page = provider
                .members(
                    group,
                    MemberFilter::Current,
                    after.as_ref(),
                    PAGE_MAX as usize,
                )
                .await
                .ok()?;
            sum += page.items.len();
            match page.next {
                Some(n) => after = Some(n),
                None => return u32::try_from(sum).ok(),
            }
        }
        None
    }
}
