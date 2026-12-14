//! What the maker does where no neighbour is linked: the socket of the module person, else no people.
//!
//! Pattern: Chain of Responsibility (second and third link after `LinkedRoute`): the socket place of the module person if the
//! system gives one, with the NARROW client ([`NamesRoute`]: names and the human/AI mark only, never `person.facts`); else
//! [`build_without_people`] with the one line that says so. Deviation: the start value of `fs-rpc` 0.6.6 carries no place of the
//! person module, so the place is looked up as the shipped service does it (`PersonPlace::standard`: `XDG_RUNTIME_DIR` and the
//! program file next to the running one or in /usr/bin).

use std::io;

use fs_rpc::{Made, Start};

use crate::build::build_without_people;
use crate::forms::PROVIDER;

/// The module for a start without a linked neighbour: over the socket of the module person at `place`, or without people.
///
/// # Errors
/// As [`build`](crate::build).
#[cfg(feature = "service")]
pub async fn made_without_link(
    start: &Start,
    place: Option<crate::person_place::PersonPlace>,
) -> io::Result<Box<dyn Made>> {
    use std::sync::Arc;

    use crate::person_facts::PersonFactsClient;
    use crate::person_names::PersonNames;
    use crate::person_route::PersonRoute;
    use crate::route_names::NamesRoute;

    let Some(place) = place else {
        say_without_people();
        return Ok(Box::new(build_without_people(start).await?));
    };
    eprintln!(
        "{PROVIDER}: no linked person neighbour; names and the human/AI mark come over the socket of the module person (read only)."
    );
    let route: Arc<dyn PersonRoute> = Arc::new(NamesRoute::new(place));
    let names = Arc::new(PersonNames::over(Arc::clone(&route)));
    let facts = Arc::new(PersonFactsClient::over(route));
    Ok(Box::new(crate::build::build(start, names, facts).await?))
}

/// [`made_without_link`] with the place the system gives (`None` where it gives none).
pub(crate) async fn without_link(start: &Start) -> io::Result<Box<dyn Made>> {
    #[cfg(feature = "service")]
    {
        let running = std::env::current_exe().unwrap_or_default();
        made_without_link(start, crate::person_place::PersonPlace::standard(&running)).await
    }
    #[cfg(not(feature = "service"))]
    {
        say_without_people();
        Ok(Box::new(build_without_people(start).await?))
    }
}

/// The one line on stderr (as the service logs its other lines) when the module starts without a way to the people; no person data.
fn say_without_people() {
    eprintln!(
        "{PROVIDER}: started WITHOUT a way to the people: no connected person neighbour answered and no socket of the module person is known, so adding members is off \
         (group.member.add is not offered, names are not shown). Start the module person first and link it as a \
         neighbour of the group module."
    );
}
