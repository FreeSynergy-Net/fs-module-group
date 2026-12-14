//! The scopes of the rows beyond `groups` and `members`: one reading object per scope, and the one command that opens one.
//!
//! Pattern: Query Object in a Registry – a [`Reading`] knows its scope (`nestings?group=..&side=child`), checks the arguments of a
//! command into that scope, and reads the rows of it through the contract. The same object serves `page` (the rows) and the read
//! command (the scope and the count of the first page), so there is one reader of the data, not two. A new scope is a new object and
//! one line of [`readings`]. Deviation: the contract lists of nestings, requests, invitations and ancestors have no cursor, so the
//! cursor of those is the index of the next row.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use fs_kernel_group_directory::groups::shared::ObjectId;
use fs_kernel_interfaces::module::{
    Applied, Context, Invocation, Page, PageQuery, RecordView, Refusal,
};
use fs_kernel_registry::{Keyed, Registry};

use crate::args::{bad, collect, id_of, limit_of, record_id};
use crate::contract::GroupContract;
use crate::core::GroupCore;
use crate::errors::no_expect;
use crate::forms::{SCOPE_ANCESTORS, SCOPE_DESCENDANTS, refuse};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::invite_reads::{Invitations, Mine};
use crate::nest_reads::{Effective, NestingRequests, Nestings, Tree};
use crate::reads::counted;
use crate::shower::Shower;
use crate::write_args::group_of;

/// One page of rows and the cursor of the next one (none = the last page).
pub(crate) struct Found {
    pub rows: Vec<RecordView>,
    pub next: Option<String>,
}

/// The answer of a reading: a boxed local future (modules run in a `LocalSet`).
pub(crate) type Rows<'a> = Pin<Box<dyn Future<Output = Result<Found, Refusal>> + 'a>>;

/// What a reading asks the contract with: the provider as the person of the request, and the names of people.
pub(crate) struct Env<'a, G> {
    pub provider: &'a G,
    pub shower: &'a Shower,
}

/// Pattern: Query Object – one scope of the form `rows`; its key is the head of the scope.
pub(crate) trait Reading<G>: Keyed {
    /// The arguments of the command that opens it (the group is one of them where the scope is about a group).
    fn args(&self) -> &'static [&'static str];
    /// The scope the arguments name; a missing or unknown argument is refused with its field.
    fn scope(&self, got: &BTreeMap<String, String>) -> Result<String, Refusal>;
    /// The rows of `scope` from `cursor`, at most `size`.
    fn rows<'a>(
        &'a self,
        env: Env<'a, G>,
        scope: &'a str,
        cursor: &'a str,
        size: usize,
    ) -> Rows<'a>;
}

/// The readings of the module, by head of the scope.
pub(crate) type Readings<G> = Registry<dyn Reading<G>>;

/// The head of a scope: the text before the `?`.
pub(crate) fn head_of(scope: &str) -> &str {
    scope.split_once('?').map_or(scope, |(h, _)| h)
}

/// The pairs of a scope of the head `head`; a part that is not in `allowed` is refused with the list.
pub(crate) fn parts(
    scope: &str,
    head: &str,
    allowed: &[&str],
) -> Result<BTreeMap<String, String>, Refusal> {
    let mut got = BTreeMap::new();
    for (k, v) in form_urlencoded::parse(scope.split_once('?').map_or("", |(_, q)| q).as_bytes()) {
        if !allowed.contains(&&*k) {
            return Err(refuse(
                "unknown-scope",
                404,
                format!(
                    "the scope {head:?} has no part {k:?} ({})",
                    allowed.join(", ")
                ),
            ));
        }
        got.insert(k.into_owned(), v.into_owned());
    }
    Ok(got)
}

/// The scope of `head` with the pairs that are given (a pair without a value is left out).
pub(crate) fn made(head: &str, pairs: &[(&str, Option<&str>)]) -> String {
    let mut q = form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        if let Some(v) = v {
            q.append_pair(k, v);
        }
    }
    match q.finish() {
        q if q.is_empty() => head.to_owned(),
        q => format!("{head}?{q}"),
    }
}

/// The group a `group` part names: an id, nothing else (a command resolves a name before it makes the scope).
pub(crate) fn group_part(got: &BTreeMap<String, String>) -> Result<ObjectId, Refusal> {
    let text = got
        .get("group")
        .ok_or_else(|| bad("group", "is missing (urn:uuid:...)"))?;
    id_of(text).ok_or_else(|| bad("group", "is no group id (urn:uuid:...)"))
}

/// A list the contract gives whole, cut into the page after `cursor` (the index of the next row), at most `size`.
pub(crate) fn paged<T>(
    all: Vec<T>,
    cursor: &str,
    size: usize,
    row: impl FnMut(T) -> RecordView,
) -> Result<Found, Refusal> {
    let from: usize = if cursor.is_empty() {
        0
    } else {
        cursor
            .parse()
            .map_err(|_| bad("cursor", "is not a cursor of this list"))?
    };
    let total = all.len();
    let rows = all.into_iter().skip(from).take(size).map(row).collect();
    let end = from.saturating_add(size);
    Ok(Found {
        rows,
        next: (end < total).then(|| end.to_string()),
    })
}

impl<G: GroupContract> GroupCore<G> {
    /// The form `rows@1.0.0` for a scope of a reading.
    pub(crate) async fn reading_page(
        &self,
        reading: &dyn Reading<G>,
        provider: &G,
        q: &PageQuery,
    ) -> Result<Page, Refusal> {
        let wanted = (q.limit != 0).then(|| q.limit.to_string());
        let size = limit_of(wanted.as_ref())? as usize;
        let shower = self.shower();
        let found = reading
            .rows(
                Env {
                    provider,
                    shower: &shower,
                },
                &q.scope,
                &q.cursor,
                size,
            )
            .await?;
        let mut page = Page::default();
        page.records = found.rows;
        page.next = found.next.unwrap_or_default();
        Ok(page)
    }
}

/// A read command that opens a reading: it answers the scope to open (`record`) and the count of the first page, as `group.list`.
pub(crate) struct OpenReading {
    pub key: &'static str,
    pub reading: &'static str,
    pub word: &'static str,
}

impl Keyed for OpenReading {
    fn key(&self) -> &str {
        self.key
    }
}

impl<G: GroupContract> GroupCommand<G> for OpenReading {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let reading = unit
                .readings
                .get(self.reading)
                .ok_or_else(|| refuse("internal", 500, format!("no reading {:?}", self.reading)))?;
            let mut got = collect(&c.args, reading.args())?;
            no_expect(c)?;
            if reading.args().contains(&"group") {
                let found = group_of(
                    &*unit.provider,
                    c.record.as_deref(),
                    got.get("group"),
                    false,
                )
                .await?;
                if let Some(id) = found {
                    got.insert("group".to_owned(), record_id(id));
                }
            }
            let scope = reading.scope(&got)?;
            let size = limit_of(got.get("limit"))? as usize;
            let cursor = got.get("cursor").map_or("", String::as_str);
            let env = Env {
                provider: &*unit.provider,
                shower: &unit.shower,
            };
            let found = reading.rows(env, &scope, cursor, size).await?;
            let mut done = Applied::default();
            done.text = counted(self.word, found.rows.len(), found.next.is_some());
            done.record = scope;
            Ok(done)
        })
    }
}

/// Every scope of the module beyond `groups` and `members`: the ONE place of registration.
pub(crate) fn readings<G: GroupContract>() -> Readings<G> {
    let all: [Box<dyn Reading<G>>; 7] = [
        Box::new(Nestings),
        Box::new(NestingRequests),
        Box::new(Tree {
            head: SCOPE_ANCESTORS,
        }),
        Box::new(Tree {
            head: SCOPE_DESCENDANTS,
        }),
        Box::new(Effective),
        Box::new(Invitations),
        Box::new(Mine),
    ];
    let mut readings = Readings::new();
    for one in all {
        readings
            .register(one)
            .expect("the scope heads are different, non-empty constants");
    }
    readings
}
