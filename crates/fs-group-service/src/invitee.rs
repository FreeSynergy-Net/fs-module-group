//! The person an invitation is for: a profile she already has, or an address that is proposed first.
//!
//! Pattern: Adapter (over the port `PersonDirectory`) with propose-first – an invitation is personal to a `PersonRef` and never to a free
//! address (one-person rule, ADR 0058, 0085). A call names the person (`me` or her reference) OR an address; an address is looked up
//! (`find_by_address`) and, where nobody has it, proposed (`propose`: an entry in the state "proposed", never a free name). The
//! module person decides what an address is; this module never reads or writes its store.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_group_directory::groups::PersonDirectory;
use fs_group_directory::groups::shared::PersonRef;
use fs_interfaces::module::{Context, Refusal};

use crate::args::bad;
use crate::errors::refusal_of;
use crate::write_args::person_of;

/// The person the arguments `person` or `address` name: exactly one of the two.
pub(crate) async fn invitee_of(
    cx: &Context,
    names: &dyn PersonDirectory,
    got: &BTreeMap<String, String>,
) -> Result<PersonRef, Refusal> {
    let part = |k: &str| got.get(k).map(|t| t.trim()).filter(|t| !t.is_empty());
    match (part("person"), part("address")) {
        (Some(p), None) => person_of(cx, Some(p)),
        (None, Some(uri)) => proposed(names, uri).await,
        (Some(_), Some(_)) => Err(bad("address", "and `person` are both given: name one")),
        (None, None) => Err(bad("person", "or `address` is needed")),
    }
}

/// The person who has `uri`, or the entry proposed for it.
async fn proposed(names: &dyn PersonDirectory, uri: &str) -> Result<PersonRef, Refusal> {
    if !uri.contains(':') || uri.starts_with("urn:") {
        return Err(bad("address", "is an address with its scheme (mailto:...)"));
    }
    if let Some(known) = names
        .find_by_address(uri)
        .await
        .map_err(|e| refusal_of(&e))?
    {
        return Ok(known);
    }
    names.propose(uri, uri).await.map_err(|e| refusal_of(&e))
}
