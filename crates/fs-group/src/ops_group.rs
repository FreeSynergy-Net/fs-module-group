//! Creating and changing a group: one transaction each over the envelope, the group row and (for `create`) the first owner.
//!
//! Pattern: Transaction script (check the input, then write; compare-and-set on the revision of the envelope).
//! Changing `sensitive` asks the rule crate over the edges (`ModeConflict`). Not here: the KI rules of a group.

use fs_kernel_group_directory::groups::shared::Utc;
use fs_kernel_group_directory::groups::shared::{ObjectId, Revision};
use fs_kernel_group_directory::groups::{
    Error, Group, GroupDraft, GroupField, GroupPatch, HistoryKind, Result, Right,
};
use fs_kernel_group_directory::reference_of;
use fs_objects::v5::envelope;

use crate::as2::GROUP_TYPE;
use crate::asker::Asker;
use crate::check;
use crate::codec::adapt;
use crate::history;
use crate::owner::first_owner;
use crate::registry::GROUP;
use crate::rows::{load, values};
use crate::tx::Tx;

/// Create a group; the asking person becomes its first owner.
///
/// # Errors
/// `Forbidden(Manage)` (the asker is not a human), `Invalid` (a field), `Storage`.
pub async fn create(c: Tx<'_>, a: &Asker<'_>, d: GroupDraft) -> Result<Group> {
    let r = create_in(&c, a, d).await;
    c.finish(r).await
}

async fn create_in(c: &Tx<'_>, a: &Asker<'_>, d: GroupDraft) -> Result<Group> {
    let (actor, now) = (a.actor(), a.now());
    let id = fs_objects::v5::new_id(now).map_err(adapt)?;
    // The first owner is a member of the new group: only a human may become one (an AI never; fail closed, before anything is checked).
    a.need_human(id, Right::Manage)?;
    let mut problems = Vec::new();
    check::name(&d.name, &mut problems);
    check::kind(d.kind.as_deref(), &mut problems);
    check::description(d.description.as_deref(), &mut problems);
    check::mirrored(d.mirror, d.sensitive, &mut problems);
    check::done(problems)?;
    envelope::insert(c.inner(), id, GROUP_TYPE, &d.name, actor, now)
        .await
        .map_err(adapt)?;
    let group = Group {
        id,
        reference: reference_of(id),
        revision: Revision(1),
        name: d.name,
        kind: d.kind,
        description: d.description,
        default_mode: d.default_mode,
        visibility: d.visibility,
        sensitive: d.sensitive,
        mirror: d.mirror,
        created: Utc::from_millis(now),
        created_by: actor.clone(),
        updated: Utc::from_millis(now),
    };
    c.insert(&GROUP, values(&group)).await?;
    history::append(c, id, actor, now, &HistoryKind::Created).await?;
    first_owner(c, id, &group.name, actor, now).await?;
    Ok(group)
}

/// Change a group (`None` = field stays, `Some(None)` clears an optional field); nothing changed is no write.
///
/// # Errors
/// `NotFound` (unknown or in the trash), `Forbidden(Manage)`, `Changed`, `Invalid`.
pub async fn update(
    c: Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    p: GroupPatch,
) -> Result<Group> {
    let r = update_in(&c, a, id, expected, p).await;
    c.finish(r).await
}

async fn update_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    id: ObjectId,
    expected: Revision,
    p: GroupPatch,
) -> Result<Group> {
    a.not_hidden(id)?;
    let (actor, now) = (a.actor(), a.now());
    let old = match load(c, id).await? {
        Some(row) if row.deleted.is_none() => row.group,
        _ => return Err(crate::codec::no_group(id)),
    };
    a.need_write(c, id, Right::Manage).await?;
    if old.revision != expected {
        return Err(Error::Changed {
            current: old.revision,
        });
    }
    let mut new = old.clone();
    let mut problems = Vec::new();
    let mut changed = Vec::new();
    if let Some(v) = p.name.filter(|v| *v != old.name) {
        check::name(&v, &mut problems);
        new.name = v;
        changed.push(GroupField::Name);
    }
    if let Some(v) = p.kind.filter(|v| *v != old.kind) {
        check::kind(v.as_deref(), &mut problems);
        new.kind = v;
        changed.push(GroupField::Kind);
    }
    if let Some(v) = p.description.filter(|v| *v != old.description) {
        check::description(v.as_deref(), &mut problems);
        new.description = v;
        changed.push(GroupField::Description);
    }
    if let Some(v) = p.default_mode.filter(|v| *v != old.default_mode) {
        new.default_mode = v;
        changed.push(GroupField::DefaultMode);
    }
    if let Some(v) = p.visibility.filter(|v| *v != old.visibility) {
        new.visibility = v;
        changed.push(GroupField::Visibility);
    }
    if let Some(v) = p.sensitive.filter(|v| *v != old.sensitive) {
        new.sensitive = v;
        changed.push(GroupField::Sensitive);
    }
    if let Some(v) = p.mirror.filter(|v| *v != old.mirror) {
        new.mirror = v;
        changed.push(GroupField::Mirror);
    }
    check::mirrored(new.mirror, new.sensitive, &mut problems);
    check::done(problems)?;
    if changed.is_empty() {
        return Ok(old);
    }
    if new.sensitive != old.sensitive {
        // A group in an arc cannot turn sensitive (or plain) while it still joins a group of the other kind: the rule crate decides.
        crate::nest_load::load(c, fs_lib_group_nesting::DepthLimit::default(), false)
            .await?
            .tree
            .set_sensitive(&id, new.sensitive)
            .map_err(crate::nest_error::contract)?;
    }
    let name = (new.name != old.name).then_some(new.name.as_str());
    new.revision = envelope::bump(c.inner(), id, expected, name, now)
        .await
        .map_err(adapt)?;
    new.updated = Utc::from_millis(now);
    c.upsert(&GROUP, &["id"], values(&new)).await?;
    history::append(c, id, actor, now, &HistoryKind::Updated { fields: changed }).await?;
    Ok(new)
}
