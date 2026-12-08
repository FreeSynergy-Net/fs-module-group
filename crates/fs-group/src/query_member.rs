//! Reading memberships: the direct list of a group (current, former, all), the effective list, the groups of a person.
//!
//! Pattern: Query object (SQL built from the typed filter, values bound; order and cursor are the `sequence` of the
//! row, see `rows_member`). Stage 1 has no nesting, so the effective members are the current direct members, each
//! person once (the first of her rows names the origin), and nothing is inherited.

use fs_group_directory::groups::shared::{ObjectId, Page, PersonArt, PersonRef, Place};
use fs_group_directory::groups::{
    EffectiveGroup, EffectiveMember, Error, Field, MemberFilter, Membership, Result,
};

use crate::codec::{id_value, no_group, person_values};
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
    actor: &PersonRef,
    group: ObjectId,
    filter: MemberFilter,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<Membership>> {
    open(c, group, actor).await?;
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

/// The effective members of `group`: each current person once, in the order she first joined.
///
/// # Errors
/// As [`members`].
pub async fn effective(
    c: &Tx<'_>,
    actor: &PersonRef,
    group: ObjectId,
    after: Option<&Place>,
    size: usize,
) -> Result<Page<EffectiveMember>> {
    open(c, group, actor).await?;
    let sql =
        format!("{SELECT} WHERE m.grp = ? AND {LIVING} AND m.until IS NULL ORDER BY m.sequence");
    let from = after_of(after);
    let mut seen: Vec<PersonRef> = Vec::new();
    let mut items: Vec<(i64, EffectiveMember)> = Vec::new();
    for r in c.query(&sql, vec![id_value(group)]).await? {
        let row = read(&r)?;
        let person = row.membership.person.clone();
        if seen.contains(&person) {
            continue;
        }
        seen.push(person.clone());
        if row.sequence > from {
            items.push((
                row.sequence,
                EffectiveMember {
                    person,
                    direct: Some(row.membership.id),
                    inherited: Vec::new(),
                },
            ));
        }
    }
    let size = size.max(1);
    let more = items.len() > size;
    items.truncate(size);
    let next = more.then(|| items.last().map(|(s, _)| place(*s))).flatten();
    Ok(Page {
        items: items.into_iter().map(|(_, e)| e).collect(),
        next,
    })
}

/// The groups `person` is a current member of, as far as `actor` may see them (her own groups always).
///
/// # Errors
/// `WrongArt` for a group or an organisation, `Storage`.
pub async fn groups_of(
    c: &Tx<'_>,
    actor: &PersonRef,
    person: &PersonRef,
) -> Result<Vec<EffectiveGroup>> {
    if matches!(person.art, PersonArt::Group | PersonArt::Organization) {
        return Err(Error::WrongArt {
            field: Field::Person,
            got: person.art,
        });
    }
    let [pid, part, _] = person_values(person)?;
    let sql = format!(
        "{SELECT} WHERE m.person_id = ? AND m.person_art = ? AND m.until IS NULL AND {LIVING} \
         ORDER BY og.name_sort, g.id, m.sequence"
    );
    let mut out: Vec<EffectiveGroup> = Vec::new();
    for r in c.query(&sql, vec![pid, part]).await? {
        let m = read(&r)?.membership;
        if out.iter().any(|g| g.group == m.group) {
            continue;
        }
        let Some(g) = load(c, m.group).await? else {
            continue;
        };
        if person == actor
            || may_see(c, m.group, g.group.visibility, g.group.sensitive, actor).await?
        {
            out.push(EffectiveGroup {
                group: m.group,
                direct: Some(m.id),
                inherited: Vec::new(),
            });
        }
    }
    Ok(out)
}
