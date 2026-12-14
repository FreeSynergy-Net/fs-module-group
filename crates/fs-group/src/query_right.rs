//! Reading rights: the grants of a group, the answer of `may_do`, and what the asker may.
//!
//! Pattern: Query object (nothing is written). The rule is `holding`; this file adds who may ask and what is hidden: a group the
//! asker may not know of is `NotFound`, the holder group of a `ViaGroup` answer is left out when she may not read it.

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef};
use fs_kernel_group_directory::groups::{Decision, Error, Field, Grant, Reason, Result, Right};
use fs_kernel_group_directory::id_of_reference;

use crate::asker::Asker;
use crate::grants;
use crate::holding::decide;
use crate::rows;
use crate::tx::Tx;

/// Every right, weakest first (the order of the answer of `my_rights`).
const ALL: [Right; 4] = [
    Right::Read,
    Right::AddMembers,
    Right::RemoveMembers,
    Right::Manage,
];

/// The grants in force at `group` (`Read` needed).
///
/// # Errors
/// `NotFound`, `Forbidden(Read)`.
pub async fn grants_of(c: &Tx<'_>, a: &Asker<'_>, group: ObjectId) -> Result<Vec<Grant>> {
    let row = a.open(c, group).await?;
    if !a.can_read(c, &row).await? {
        return Err(Error::Forbidden {
            group,
            right: Right::Read,
        });
    }
    Ok(grants::of_group(c, group)
        .await?
        .into_iter()
        .filter(|g| !holder_hidden(a, g))
        .collect())
}

/// Whether the holder of a grant is a group hidden from the asker (such a grant is left out of every answer).
fn holder_hidden(a: &Asker<'_>, g: &Grant) -> bool {
    g.holder.art == PersonArt::Group && id_of_reference(&g.holder.id).is_some_and(|h| a.hides(h))
}

/// Whether `who` may `right` at `group`, with the reason; in doubt no. `agent` is what the facts port says of `who`.
///
/// # Errors
/// `NotFound`, `WrongArt` for a group or an organisation.
pub async fn may_do(
    c: &Tx<'_>,
    a: &Asker<'_>,
    agent: Option<bool>,
    group: ObjectId,
    who: &PersonRef,
    right: Right,
) -> Result<Decision> {
    a.open(c, group).await?;
    if matches!(who.art, PersonArt::Group | PersonArt::Organization) {
        return Err(Error::WrongArt {
            field: Field::Person,
            got: who.art,
        });
    }
    if right == Right::Manage {
        match agent {
            Some(false) => {}
            Some(true) => return Ok(no(Reason::Agent)),
            None => return Ok(no(Reason::AiStatusUnknown)),
        }
    }
    let mut d = decide(c, group, who, right).await?;
    if let Reason::ViaGroup {
        grant,
        holder: Some(h),
    } = d.reason
    {
        let shown = match rows::load(c, h).await? {
            Some(r) => a.can_read(c, &r).await?,
            None => false,
        };
        d.reason = Reason::ViaGroup {
            grant,
            holder: shown.then_some(h),
        };
    }
    Ok(d)
}

fn no(reason: Reason) -> Decision {
    Decision {
        allowed: false,
        reason,
    }
}

/// The rights the asker holds at `group` (an AI never `Manage`).
///
/// # Errors
/// `NotFound`.
pub async fn my_rights(c: &Tx<'_>, a: &Asker<'_>, group: ObjectId) -> Result<Vec<Right>> {
    a.open(c, group).await?;
    let mut out = Vec::new();
    for right in ALL {
        if right == Right::Manage && !a.is_human() {
            continue;
        }
        if decide(c, group, a.actor(), right).await?.allowed {
            out.push(right);
        }
    }
    Ok(out)
}
