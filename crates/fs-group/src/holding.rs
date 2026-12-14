//! What a person holds at a group: the one rule behind `may_do`, `my_rights` and every right check of a write.
//!
//! Pattern: Specification (one pure-looking question, "does this person hold this right at this group, and why", answered from
//! the owner and manager roles, the grants held by the person, and the grants held by a group she is an effective member of).
//! The rights of a role or a grant live here and nowhere else; the writes only ask. Rights AT a group never travel over an edge
//! to another group; only the members of a holder group travel (the effective members of the rule crate).

use fs_kernel_group_directory::groups::shared::{ObjectId, PersonArt, PersonRef};
use fs_kernel_group_directory::groups::{Decision, Reason, Result, Right};
use fs_kernel_group_directory::id_of_reference;
use fs_lib_group_nesting::DepthLimit;

use crate::grants;
use crate::nest_load::{WhoKey, load};
use crate::standing::managing_membership;
use crate::tx::Tx;

/// Whether a held right covers the wanted one: `Manage` covers every right, and every right covers `Read`.
#[must_use]
pub fn covers(held: Right, wanted: Right) -> bool {
    held == Right::Manage || held == wanted || wanted == Right::Read
}

/// The decision for `who` and `right` at `group` (the group is known to exist; the caller checked that).
///
/// # Errors
/// `Storage`.
pub async fn decide(
    c: &Tx<'_>,
    group: ObjectId,
    who: &PersonRef,
    right: Right,
) -> Result<Decision> {
    if let Some(membership) = managing_membership(c, group, who).await? {
        return Ok(allowed(Reason::Holder { grant: membership }));
    }
    let all = grants::of_group(c, group).await?;
    let covering: Vec<_> = all.iter().filter(|g| covers(g.right, right)).collect();
    if let Some(g) = covering.iter().find(|g| g.holder == *who) {
        return Ok(allowed(Reason::Holder { grant: g.id }));
    }
    let by_group: Vec<_> = covering
        .iter()
        .filter(|g| g.holder.art == PersonArt::Group)
        .collect();
    if !by_group.is_empty() {
        let tree = load(c, DepthLimit::default(), true).await?.tree;
        let key = WhoKey::of(who);
        for g in by_group {
            let Some(holder) = id_of_reference(&g.holder.id) else {
                continue;
            };
            if tree
                .effective_members(&holder)
                .iter()
                .any(|m| m.person == key)
            {
                return Ok(allowed(Reason::ViaGroup {
                    grant: g.id,
                    holder: Some(holder),
                }));
            }
        }
    }
    Ok(Decision {
        allowed: false,
        reason: Reason::NoGrant,
    })
}

fn allowed(reason: Reason) -> Decision {
    Decision {
        allowed: true,
        reason,
    }
}
