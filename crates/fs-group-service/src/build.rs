//! The ONE way the group module comes into being, for both composition roots: the service binary (`serve.rs`) and the maker of
//! a linked program (`maker.rs`).
//!
//! Pattern: Factory Method - the data folder, the owner (ready, never asked for here), who on a connection is a person and the
//! port to the names of people come from the composition root; no owner, a data folder that is not private or a store that fails
//! make no module. Deviation: the store of `fs-group` reads the system clock itself (its `Clock` cannot take the one of the start
//! value), and the names are not part of the start value, so they are a second argument.

use std::io;
use std::sync::Arc;

use fs_group::{Clock, LocalGroups};
use fs_group_directory::groups::{GroupMemberships, GroupRecords, PersonDirectory, PersonFacts};
use fs_rpc::{Ports, Start, prepare_data_dir};

use crate::core::GroupCore;
use crate::errors::refusal_of;
#[cfg(feature = "maker")]
use crate::no_people::NoPeople;
use crate::no_roles::NoRoles;
use crate::service::GroupService;

/// The name in front of every line of the module.
pub(crate) const NAME: &str = "fs-group-service";

/// The module over its store `objects.db` in [`Start::data`], showing names from `names`. Call it inside the `LocalSet` of the
/// program.
///
/// # Errors
/// The start value has no owner (nothing is made or opened then), the data folder is not private to this user or cannot be
/// made, or the store does not open.
pub async fn build(
    start: &Start,
    names: Arc<dyn PersonDirectory>,
    facts: Arc<dyn PersonFacts>,
) -> io::Result<GroupService<LocalGroups>> {
    let (core, ports) = parts(start, names, facts).await?;
    Ok(build_over(core, ports))
}

/// [`build`] for a root that has no way to ask about people: no member name is shown, `group.member.add` is not offered and
/// is refused as `people-unavailable`.
///
/// # Errors
/// As [`build`].
#[cfg(feature = "maker")]
pub(crate) async fn build_without_people(start: &Start) -> io::Result<GroupService<LocalGroups>> {
    let (core, ports) = parts(start, Arc::new(NoPeople), Arc::new(NoPeople)).await?;
    Ok(build_over(core.without_people(), ports))
}

async fn parts(
    start: &Start,
    names: Arc<dyn PersonDirectory>,
    facts: Arc<dyn PersonFacts>,
) -> io::Result<(GroupCore<LocalGroups>, Ports)> {
    let me = start
        .owner()
        .cloned()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "the start value has no owner"))?;
    let ports = start.ports()?;
    let data = prepare_data_dir(start.data())?;
    let file = data.join("objects.db");
    let path = file
        .to_str()
        .ok_or_else(|| io::Error::other("the data folder has no text name"))?;
    let store = LocalGroups::open(path, me.clone(), Clock::system(), facts, Arc::new(NoRoles))
        .await
        .map_err(|e| io::Error::other(refusal_of(&e).detail))?
        .with_people(Arc::clone(&names));
    let rules = Box::new(crate::rules::GroupRules::new(me));
    Ok((GroupCore::local(Arc::new(store), names, rules), ports))
}

/// A core (over the store, or over the sample data) behind the door.
///
/// # Panics
/// Outside a `LocalSet`.
#[must_use]
pub fn build_over<G: GroupRecords + GroupMemberships + 'static>(
    core: GroupCore<G>,
    ports: Ports,
) -> GroupService<G> {
    GroupService::guarding(core, ports, |why| {
        eprintln!("{NAME}: connection dropped, the system did not say who it is: {why:?}");
    })
}
