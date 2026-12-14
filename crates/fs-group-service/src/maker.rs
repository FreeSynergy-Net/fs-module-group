//! The maker of the group module for a program that links it in.
//!
//! Pattern: Abstract Factory (`fs_rpc::Maker`, key = provider id) over the one [`build`]. It needs the module `person` made
//! first (the root learns the owner there) and DECLARES what it reads of it (`reads()`: the kinds `Person` and `PersonFacts`);
//! the module person lists `group` as a reader (`readable_by`), and only then does the root give the start value the read link.
//! With the link the names and the human mark come through it ([`LinkedRoute`]); without one (no neighbour wired, or the person
//! does not answer) no name is shown and nobody can be added as a member or offered to be ([`NoPeople`](crate::no_people::NoPeople),
//! fail closed). It reads no environment, no user id and no time zone. The catalog is compiled
//! in from copies inside the crate (`data/`), each held byte for byte equal to the installed file by a test; the words
//! (`data/texts/`) are packed from `texts/` as the packaging step packs them, held by `tests/packed_texts.rs`.

use std::io;
use std::pin::Pin;

use std::sync::{Arc, OnceLock};

use fs_group::LocalGroups;
use fs_kernel_registry::Keyed;
use fs_rpc::{CatalogFile, KindSet, Made, Maker, Start};
use fs_types::{CheckedName as _, KindName};

use crate::build::{build, build_without_people};
use crate::forms::PROVIDER;
use crate::person_facts::PersonFactsClient;
use crate::person_names::PersonNames;
use crate::person_route::{KIND_FACTS, KIND_PERSON, PersonRoute};
use crate::route_linked::LinkedRoute;
use crate::service::GroupService;

/// The files an installed module has in its folder, with its packed words (installed below `texts/`). The list is generated.
const CATALOG: &[CatalogFile] = &include!("../data/catalog.rs");

/// The maker of the module `group` (always over its store, never over the sample data).
#[derive(Clone, Copy, Debug, Default)]
pub struct GroupMaker;

/// The entry point every linked module has at its lib root: what a generated program lists.
#[must_use]
pub fn maker() -> Box<dyn Maker> {
    Box::new(GroupMaker)
}

impl Keyed for GroupMaker {
    fn key(&self) -> &str {
        PROVIDER
    }
}

impl Maker for GroupMaker {
    fn needs(&self) -> &[&str] {
        &["person"]
    }

    /// The kinds of the module person this module reads over the link of a neighbour (the module person lists `group` as reader).
    fn reads(&self) -> &KindSet {
        static READS: OnceLock<KindSet> = OnceLock::new();
        READS.get_or_init(|| {
            let kind = |k| KindName::parse(k).expect("the kind constants are well formed names");
            KindSet::of([kind(KIND_PERSON), kind(KIND_FACTS)])
        })
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        CATALOG
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let made: Box<dyn Made> =
                if let Some(link) = LinkedRoute::connect(start.neighbours()).await {
                    let route: Arc<dyn PersonRoute> = Arc::new(link);
                    let names = Arc::new(PersonNames::over(Arc::clone(&route)));
                    let facts = Arc::new(PersonFactsClient::over(route));
                    Box::new(build(&start, names, facts).await?)
                } else {
                    say_without_people();
                    Box::new(build_without_people(&start).await?)
                };
            Ok(made)
        })
    }
}

/// The one line on stderr (as the service logs its other lines) when the module starts without a way to the people; no person data.
fn say_without_people() {
    eprintln!(
        "{PROVIDER}: started WITHOUT a way to the people: no connected person neighbour answered, so adding members is off \
         (group.member.add is not offered, names are not shown). Start the module person first and link it as a \
         neighbour of the group module."
    );
}

impl Made for GroupService<LocalGroups> {}
