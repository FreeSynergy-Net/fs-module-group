//! The port to the people where the module cannot ask anybody. TEST DOUBLE and linked-program root only: the shipped service never
//! falls back to it (it refuses to start without the place of the module person, see `PersonPlace::required`).
//!
//! Pattern: Null Object (`PersonDirectory`) - every question is `Unavailable(People)`: no name is shown, nobody can be added as a
//! member, nothing is made up. For a program that links the module in (the start value of `fs-rpc` carries no way to ask another
//! module for names yet) and for a service that does not know where the module person is.

use async_trait::async_trait;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{Error, PersonDirectory, PersonFacts, Result, Unreachable};

/// Nobody to ask.
pub(crate) struct NoPeople;

#[async_trait]
impl PersonDirectory for NoPeople {
    async fn find_by_address(&self, _uri: &str) -> Result<Option<PersonRef>> {
        Err(Error::Unavailable(Unreachable::People))
    }
    async fn propose(&self, _display_hint: &str, _uri: &str) -> Result<PersonRef> {
        Err(Error::Unavailable(Unreachable::People))
    }
    async fn display(&self, _person: &PersonRef) -> Result<Option<(String, Option<String>)>> {
        Err(Error::Unavailable(Unreachable::People))
    }
}

/// Nobody to ask about who is a human either: every answer is `Unavailable(People)`, which the store reads as "may not" (nobody
/// approves a request, no sensitive group is shown, nobody is added) until a facts port of the module person is wired in.
#[async_trait]
impl PersonFacts for NoPeople {
    async fn is_agent(&self, _person: &PersonRef) -> Result<Option<bool>> {
        Err(Error::Unavailable(Unreachable::People))
    }
    async fn is_supervised(&self, _person: &PersonRef) -> Result<Option<bool>> {
        Err(Error::Unavailable(Unreachable::People))
    }
}
