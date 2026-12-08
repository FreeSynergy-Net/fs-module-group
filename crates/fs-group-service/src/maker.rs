//! The maker of the group module for a program that links it in.
//!
//! Pattern: Abstract Factory (`fs_rpc::Maker`, key = provider id) over the one [`build`]. It needs the module `person` made
//! first (the root learns the owner there); it holds no link to it, so in a linked program no name is shown and nobody can be
//! added as a member or offered to be ([`NoPeople`](crate::no_people::NoPeople), fail closed). It reads no environment, no user id and no time zone. The catalog is compiled
//! in from copies inside the crate (`data/`), each held byte for byte equal to the installed file by a test; the words
//! (`data/texts/`) are packed from `texts/` as the packaging step packs them, held by `tests/packed_texts.rs`.

use std::io;
use std::pin::Pin;

use fs_group::LocalGroups;
use fs_kernel_registry::Keyed;
use fs_rpc::{CatalogFile, Made, Maker, Start};

use crate::build::build_without_people;
use crate::forms::PROVIDER;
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

    fn catalog(&self) -> &'static [CatalogFile] {
        CATALOG
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let made: Box<dyn Made> = Box::new(build_without_people(&start).await?);
            Ok(made)
        })
    }
}

impl Made for GroupService<LocalGroups> {}
