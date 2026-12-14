//! The display name of a person for a row, asked from the port when the row is made.
//!
//! Pattern: Proxy (over the role `PersonLookup`) – one question per person, never stored; a person the port does not know shows her
//! reference, and a module with no way to the people shows no name (an empty text, never the reference as a name).

use std::sync::Arc;

use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_person_directory::PersonLookup;

/// Who says the names for the rows of one request.
#[derive(Clone)]
pub(crate) struct Shower {
    names: Arc<dyn PersonLookup>,
    people: bool,
}

impl Shower {
    pub fn new(names: Arc<dyn PersonLookup>, people: bool) -> Self {
        Self { names, people }
    }

    /// The display name for `person`, or `None` (unknown, or the module does not answer: the row shows the reference).
    pub async fn shown(&self, person: &PersonRef) -> Option<String> {
        if !self.people {
            return Some(String::new());
        }
        self.names
            .display(person)
            .await
            .ok()
            .flatten()
            .map(|shown| shown.name().to_owned())
    }
}
