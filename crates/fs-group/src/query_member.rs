//! Reading memberships: the direct list of a group (current, former, all), the effective list, the groups of a person.
//!
//! Pattern: Query object (SQL built from the typed filter, values bound; order and cursor are the `sequence` of the
//! row, see `rows_member`). The effective members and the groups of a person are computed by the rule crate over the loaded
//! tree (`nest_load`); a cursor of the effective list is the number of items already given.

use fs_kernel_group_directory::groups::shared::{ObjectId, Page, PersonArt, PersonRef, Place};
use fs_kernel_group_directory::groups::{
    EffectiveGroup, EffectiveMember, Error, Field, Inherited, MemberFilter, Membership, Result,
};

use crate::asker::Asker;
use crate::codec::{id_value, no_group};
use crate::nest_load::{Loaded, WhoKey, load as load_tree};
use crate::rows::load;
use crate::rows_member::{LIVING, Row, SELECT, read};
use crate::standing::{may_see, see_members};
use crate::tx::Tx;

/// The cursor after a row: its number in the group.
fn place(sequence: i64) -> Place {
    Place(sequence.to_string())
}

/// The number a cursor stands for (an unreadable one starts from the beginning).
fn after_of(after: Option<&Place>) -> i64 {
    after.and_then(|p| p.0.parse().ok()).unwrap_or(0)
}

/// The visible group (living, member list readable by `actor`), as a check.
async fn open(c: &Tx<'_>, group: ObjectId, actor: &PersonRef) -> Result<()> {
    match load(c, group).await? {
        Some(r) if r.deleted.is_none() => {
            see_members(c, group, r.group.visibility, r.group.sensitive, actor).await
        }
        _ => Err(no_group(group)),
    }
}

/// The direct members of `group` by `filter`, in the order they joined, `size` per page (at least one).
///
/// # Errors
/// `NotFound` (unknown or trashed group), `Forbidden(Read)`, `Storage`.
pub async fn members(
    c: &Tx<'_>,
    a: &Asker<'_>,
    group: ObjectId,
    filter: MemberFilter,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<Membership>> {
    a.not_hidden(group)?;
    open(c, group, a.actor()).await?;
    let state = match filter {
        MemberFilter::Current => " AND m.until IS NULL",
        MemberFilter::Former => " AND m.until IS NOT NULL",
        MemberFilter::All => "",
    };
    let size = size.max(1);
    let sql = format!(
        "{SELECT} WHERE m.grp = ? AND {LIVING} AND m.sequence > ?{state} ORDER BY m.sequence LIMIT {}",
        size + 1
    );
    let mut rows: Vec<Row> = Vec::new();
    for r in c
        .query(
            &sql,
            vec![id_value(group), crate::codec::int(after_of(after))],
        )
        .await?
    {
        rows.push(read(&r)?);
    }
    let more = rows.len() > size;
    rows.truncate(size);
    let next = more
        .then(|| rows.last().map(|r| place(r.sequence)))
        .flatten();
    Ok(Page {
        items: rows.into_iter().map(|r| r.membership).collect(),
        next,
    })
}

/// The effective members of `group`: its direct members and the members of every group that flows into it over the edges, each
/// person once, with where she comes from. Who joined this group first comes first, then the ones that only come in over an edge.
///
/// # Errors
/// As [`members`].
pub async fn effective(
    c: &Tx<'_>,
    asker: &Asker<'_>,
    group: ObjectId,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<EffectiveMember>> {
    asker.not_hidden(group)?;
    open(c, group, asker.actor()).await?;
    let l = load_tree(c, asker.limit(), true).await?;
    let mut found: Vec<(i64, EffectiveMember)> = Vec::new();
    for m in l.tree.effective_members(&group) {
        let Some(person) = l.persons.get(&m.person).cloned() else {
            continue;
        };
        let direct = l.direct.get(&(group, m.person.clone()));
        found.push((
            direct.map_or(i64::MAX, |d| d.sequence),
            EffectiveMember {
                person,
                direct: direct.map(|d| d.id),
                inherited: concealed(c, asker, &l, &m.inherited).await?,
            },
        ));
    }
    found.sort_by_key(|(sequence, _)| *sequence);
    let skip = after_of(after);
    let size = size.max(1);
    let rest: Vec<EffectiveMember> = found
        .into_iter()
        .skip(usize::try_from(skip).unwrap_or(usize::MAX))
        .map(|(_, e)| e)
        .collect();
    let more = rest.len() > size;
    let items: Vec<EffectiveMember> = rest.into_iter().take(size).collect();
    let next = more.then(|| place(skip + i64::try_from(items.len()).unwrap_or(0)));
    Ok(Page { items, next })
}

/// The origins as the contract shows them: a group the asker may not read is hidden (`from` empty, and the way empty if any
/// group on it is hidden).
async fn concealed(
    c: &Tx<'_>,
    asker: &Asker<'_>,
    l: &Loaded,
    origins: &[fs_lib_group_nesting::Inherited<ObjectId>],
) -> Result<Vec<Inherited>> {
    let mut ids: Vec<ObjectId> = Vec::new();
    for o in origins {
        ids.extend(o.via.iter().copied());
    }
    let readable = asker.readable_set(c, l, ids).await?;
    let can = |g: &ObjectId| readable.get(g).copied().unwrap_or(false);
    Ok(origins
        .iter()
        .map(|o| {
            let shown = o.concealed(can);
            Inherited {
                from: shown.from,
                via: shown.via,
            }
        })
        .collect())
}

/// The groups `person` is a member of, direct or over an edge, as far as `actor` may see them (her own groups always).
///
/// # Errors
/// `WrongArt` for a group or an organisation, `Storage`.
pub async fn groups_of(
    c: &Tx<'_>,
    asker: &Asker<'_>,
    person: &PersonRef,
) -> Result<Vec<EffectiveGroup>> {
    if matches!(person.art, PersonArt::Group | PersonArt::Organization) {
        return Err(Error::WrongArt {
            field: Field::Person,
            got: person.art,
        });
    }
    let actor = asker.actor();
    let l = load_tree(c, asker.limit(), true).await?;
    let key = WhoKey::of(person);
    let mut out: Vec<(String, EffectiveGroup)> = Vec::new();
    for (id, facts) in l
        .facts
        .iter()
        .filter(|(id, f)| f.living && !asker.hides(**id))
    {
        let direct = l.direct.get(&(*id, key.clone()));
        let found = if l.edges.is_empty() {
            direct.map(|_| Vec::new())
        } else {
            l.tree
                .effective_members(id)
                .into_iter()
                .find(|m| m.person == key)
                .map(|m| m.inherited)
        };
        let Some(origins) = found else { continue };
        if person != actor && !may_see(c, *id, facts.visibility, facts.sensitive, actor).await? {
            continue;
        }
        out.push((
            facts.name.to_lowercase(),
            EffectiveGroup {
                group: *id,
                direct: direct.map(|d| d.id),
                inherited: concealed(c, asker, &l, &origins).await?,
            },
        ));
    }
    out.sort_by(|a, b| (&a.0, a.1.group).cmp(&(&b.0, b.1.group)));
    Ok(out.into_iter().map(|(_, g)| g).collect())
}
