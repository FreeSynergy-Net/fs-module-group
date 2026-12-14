//! Granting and revoking a right: one transaction each over the envelope of the grant, the grant row and the log.
//!
//! Pattern: Transaction script (check in the order of the contract, then write; compare-and-set on the revision of the grant's
//! envelope). `Manage` of the group is needed for both. The rules of AI holders ask the facts of the holder, handed in by the door.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef, Revision, Utc};
use fs_kernel_group_directory::groups::{
    Error, Field, Grant, HistoryKind, InForce, Missing, Result, Right,
};
use fs_kernel_group_directory::id_of_reference;
use fs_objects::v5::envelope;

use crate::ai_rule::ensure_may_hold;
use crate::as2::GRANT_TYPE;
use crate::asker::Asker;
use crate::codec::adapt;
use crate::nest_load::load;
use crate::ops_member_check::{cas_revision, holders};
use crate::tx::Tx;
use crate::{grants, history, rows};

pub use crate::ai_rule::Agent;

/// Give `holder` the right `right` at `group`.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `WrongArt(Holder)`, `AgentNotAdmin`, `AiStatusUnknown`, `AlreadyThere`.
pub async fn grant(
    c: Tx<'_>,
    a: &Asker<'_>,
    agent: Agent,
    group: ObjectId,
    holder: &PersonRef,
    right: Right,
) -> Result<Grant> {
    let r = grant_in(&c, a, agent, group, holder, right).await;
    c.finish(r).await
}

async fn grant_in(
    c: &Tx<'_>,
    a: &Asker<'_>,
    agent: Agent,
    group: ObjectId,
    holder: &PersonRef,
    right: Right,
) -> Result<Grant> {
    let row = a.open(c, group).await?;
    a.need_manage(c, group).await?;
    match holder.art {
        PersonArt::Person | PersonArt::Profile => {
            ensure_may_hold(agent, row.group.sensitive, right)?;
        }
        PersonArt::Group => {
            let Some(held) = id_of_reference(&holder.id) else {
                return Err(Error::NotFound(Missing::Person(holder.id.clone())));
            };
            match rows::load(c, held).await? {
                Some(r) if r.deleted.is_none() => {}
                _ => return Err(Error::NotFound(Missing::Group(held))),
            }
            if right == Right::Manage {
                ensure_human_member(c, a, held).await?;
            }
        }
        art => {
            return Err(Error::WrongArt {
                field: Field::Holder,
                got: art,
            });
        }
    }
    if let Some(same) = grants::of_group(c, group)
        .await?
        .into_iter()
        .find(|g| g.holder == *holder && g.right == right)
    {
        return Err(Error::AlreadyThere(same.id));
    }
    let id = fs_objects::v5::new_id(a.now()).map_err(adapt)?;
    envelope::insert(
        c.inner(),
        id,
        GRANT_TYPE,
        &row.group.name,
        a.actor(),
        a.now(),
    )
    .await
    .map_err(adapt)?;
    let made = Grant {
        id,
        revision: Revision(1),
        group,
        holder: holder.clone(),
        right,
        granted_by: a.actor().clone(),
        granted: Utc::from_millis(a.now()),
        in_force: InForce::Yes,
    };
    grants::insert(c, &made).await?;
    let entry = HistoryKind::Granted {
        holder: holder.clone(),
        right,
    };
    history::append(c, group, a.actor(), a.now(), &entry).await?;
    Ok(made)
}

/// A `Manage` grant to a group needs a human among its effective members now (the facts port decides; in doubt no): a group of AIs
/// or of unknown persons would hold the right with nobody who may use it. Refused with `AgentNotAdmin`. The last human leaving later
/// is checked where the right is used (an AI never uses it, `ai_rule`).
async fn ensure_human_member(c: &Tx<'_>, a: &Asker<'_>, held: ObjectId) -> Result<()> {
    let l = load(c, a.limit(), true).await?;
    for m in l.tree.effective_members(&held) {
        if let Some(p) = l.persons.get(&m.person)
            && a.agent_of(p).await == Some(false)
        {
            return Ok(());
        }
    }
    Err(Error::AgentNotAdmin)
}

/// Take a grant away.
///
/// # Errors
/// `NotFound`, `Forbidden(Manage)`, `Changed`, `LastManager`.
pub async fn revoke(c: Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let r = revoke_in(&c, a, id, expected).await;
    c.finish(r).await
}

async fn revoke_in(c: &Tx<'_>, a: &Asker<'_>, id: ObjectId, expected: Revision) -> Result<()> {
    let Some(g) = grants::load(c, id).await? else {
        return Err(Error::NotFound(Missing::Grant(id)));
    };
    a.open(c, g.group)
        .await
        .map_err(|_| Error::NotFound(Missing::Grant(id)))?;
    a.need_manage(c, g.group).await?;
    cas_revision(g.revision, expected)?;
    if g.right == Right::Manage && last_way_to_manage(c, g.group, id).await? {
        return Err(Error::LastManager);
    }
    grants::end(c, id, a.now()).await?;
    envelope::bump(c.inner(), id, expected, None, a.now())
        .await
        .map_err(adapt)?;
    let entry = HistoryKind::GrantRevoked {
        holder: g.holder,
        right: g.right,
    };
    history::append(c, g.group, a.actor(), a.now(), &entry).await
}

/// Whether, without the grant `except`, nobody would be left to manage `group`: no owner or manager role, no other `Manage` grant.
async fn last_way_to_manage(c: &Tx<'_>, group: ObjectId, except: ObjectId) -> Result<bool> {
    if holders(c, group).await?.0 > 0 {
        return Ok(false);
    }
    Ok(!grants::of_group(c, group)
        .await?
        .iter()
        .any(|g| g.id != except && g.right == Right::Manage))
}
