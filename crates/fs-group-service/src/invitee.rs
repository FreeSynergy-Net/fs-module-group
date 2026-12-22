//! The person an invitation is for: a profile she already has, or an address that is proposed first.
//!
//! Pattern: Adapter (over the role `PersonLookup`) with propose-first – an invitation is personal to a `PersonRef` and never to a free
//! address (one-person rule, ADR 0058, 0085). A call names the person (`me` or her reference) OR an address; an address is looked up
//! (`find_by_address`) and, where nobody has it, proposed (`propose`: an entry in the state "proposed", never a free name); an address
//! that more than one entry has is refused (`Ambiguous`: nothing is picked, nothing is created). The
//! module person decides what an address is; this module never reads or writes its store.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_interfaces::module::{Context, Refusal};
use fs_kernel_person_directory::{AddressMatch, ContactAddress, PersonLookup, ProposeEntry};

use crate::args::bad;
use crate::errors::refusal_of_lookup;
use crate::forms::refuse;
use crate::write_args::person_of;

/// The person the arguments `person` or `address` name: exactly one of the two.
pub(crate) async fn invitee_of(
    cx: &Context,
    names: &dyn PersonLookup,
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

/// The person who has `uri`, or the entry proposed for it; several holders of the address are refused.
async fn proposed(names: &dyn PersonLookup, uri: &str) -> Result<PersonRef, Refusal> {
    if !uri.contains(':') || uri.starts_with("urn:") {
        return Err(bad("address", "is an address with its scheme (mailto:...)"));
    }
    let address = ContactAddress::parse(uri)
        .map_err(|_| bad("address", "is an address with its scheme (mailto:...)"))?;
    match names
        .find_by_address(&address)
        .await
        .map_err(|e| refusal_of_lookup(&e))?
    {
        AddressMatch::Found(known) => Ok(known),
        AddressMatch::NotKnown => {
            let entry = ProposeEntry {
                display_hint: uri.to_owned(),
                address: Some(address),
                origin: None,
            };
            names
                .propose(&entry)
                .await
                .map_err(|e| refusal_of_lookup(&e))
        }
        // several entries have it: nothing is picked and nothing is created (fail closed)
        _ => Err(refuse(
            "rejected",
            409,
            "this address belongs to more than one entry: nobody is invited by it",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use fs_kernel_group_directory::groups::shared::{BasicValue as _, PersonArt};
    use fs_kernel_person_directory::{DisplayExcerpt, Result as LookupResult};
    use fs_kernel_types::Reference;

    /// Pattern: Test double (Stub) – a directory whose answer for every address is fixed.
    struct Stub(fn() -> AddressMatch);

    #[async_trait]
    impl PersonLookup for Stub {
        async fn find_by_address(&self, _: &ContactAddress) -> LookupResult<AddressMatch> {
            Ok((self.0)())
        }
        async fn propose(&self, _: &ProposeEntry) -> LookupResult<PersonRef> {
            Ok(person("urn:uuid:a"))
        }
        async fn display(&self, _: &PersonRef) -> LookupResult<Option<DisplayExcerpt>> {
            Ok(None)
        }
    }

    fn person(id: &str) -> PersonRef {
        PersonRef {
            id: Reference::parse(id).unwrap(),
            art: PersonArt::Person,
            abzug: None,
        }
    }

    const MAIL: &str = "mailto:ann@example.org";

    #[tokio::test]
    async fn an_address_of_several_entries_invites_nobody() {
        let refused = proposed(&Stub(|| AddressMatch::Ambiguous), MAIL).await;
        let no = refused.expect_err("ambiguous is refused");
        assert_eq!(no.status().code(), 409, "{no:?}");
    }

    #[tokio::test]
    async fn an_unknown_address_is_proposed_and_a_known_one_is_taken() {
        let proposed_one = proposed(&Stub(|| AddressMatch::NotKnown), MAIL).await;
        assert!(proposed_one.is_ok());
        let known = || AddressMatch::Found(person("urn:uuid:b"));
        let taken = proposed(&Stub(known), MAIL).await.unwrap();
        assert_eq!(taken.id.canonical(), "urn:uuid:b");
    }
}
