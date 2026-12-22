//! The way a question reaches the module person: ONE port, two ways (the socket of its service, or the read link of a linked
//! program).
//!
//! Pattern: Strategy – `PersonRoute` answers the two questions this module asks of the module person (the name of an account and
//! what the module says about it); `SocketRoute` asks a service over its socket, `LinkedRoute` reads the listed-neighbour link of
//! the root (`readable_by ["group"]` in the module person). The adapters `PersonNames` and `PersonFactsClient` hold one route and
//! never know which. FAIL CLOSED: a route that cannot answer is [`RouteDown`], never a default name or a default fact. The kind
//! names, the form and the wire words are the contract of the module person (card C-5 there: declared in no shared catalog yet).
//! Deviation: none.

use std::panic::{RefUnwindSafe, UnwindSafe};

use async_trait::async_trait;
use fs_kernel_interfaces::module::{Page, RecordView};
use fs_kernel_types::{BasicValue as _, Reference};

use fs_kernel_person_directory::{PersonFactsAnswer, facts_wire};

/// The kind of a person (its record id is the account).
pub(crate) const KIND_PERSON: &str = "Person";
/// The kind of what the module person says about one account.
pub(crate) const KIND_FACTS: &str = "PersonFacts";
/// The form both kinds are read in; the scope is the id of the record.
pub(crate) const FORM_RECORD: &str = "single-record@1.3.0";
/// The record id of the facts of an account is this word and the account.
const FACTS_ID_PREFIX: &str = "facts:";
/// The field with the name in the record of a person.
const PATH_NAME: &str = "name";
/// The field with the wire text of the facts in the record of the facts.
const PATH_FACTS: &str = "facts";

/// The route to the module person is down, or it did not answer as it should: nothing is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteDown;

/// The way to the module person.
#[async_trait]
pub trait PersonRoute: Send + Sync + UnwindSafe + RefUnwindSafe {
    /// The display name of the account; `Ok(None)` where the module person does not know it or gives it no name.
    ///
    /// # Errors
    /// [`RouteDown`] where it cannot be asked or does not answer as the contract says.
    async fn name_of(&self, account: &Reference) -> Result<Option<String>, RouteDown>;

    /// What the module person says about the account; `Ok(None)` where it does not know the account.
    ///
    /// # Errors
    /// [`RouteDown`] where it cannot be asked or does not answer as the contract says.
    async fn facts_of(&self, account: &Reference) -> Result<Option<PersonFactsAnswer>, RouteDown>;
}

/// The id of the record that holds the facts of `account`.
pub(crate) fn facts_id(account: &Reference) -> String {
    format!("{FACTS_ID_PREFIX}{}", account.canonical())
}

/// The name in a page that answered for `account`: the record must be the account asked for, nothing else counts.
pub(crate) fn name_in(page: &Page, account: &Reference) -> Option<String> {
    let record = only_record(page, &account.canonical())?;
    text_of(record, PATH_NAME)
}

/// The facts in a page that answered for `account`, or `Err(RouteDown)` where the record does not parse (never a guess).
pub(crate) fn facts_in(
    page: &Page,
    account: &Reference,
) -> Result<Option<PersonFactsAnswer>, RouteDown> {
    let Some(record) = only_record(page, &facts_id(account)) else {
        return Ok(None);
    };
    let text = text_of(record, PATH_FACTS).ok_or(RouteDown)?;
    facts_wire::from_text(&text)
        .map(Some)
        .map_err(|_| RouteDown)
}

fn only_record<'a>(page: &'a Page, id: &str) -> Option<&'a RecordView> {
    match page.records.as_slice() {
        [one] if one.id == id => Some(one),
        _ => None,
    }
}

fn text_of(record: &RecordView, path: &str) -> Option<String> {
    let found = record.values.iter().find(|v| v.path == path)?;
    Some(found.text.trim().to_owned()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_kernel_interfaces::decision::Answer;
    use fs_kernel_person_directory::facts_wire::to_text as encode;

    const ACCOUNT: &str = "urn:uuid:01a2728d-09e7-778a-bb28-93da3d82e57c";

    fn page(id: &str, values: &[(&str, &str)]) -> Page {
        let mut view = RecordView::default();
        view.id = id.to_owned();
        view.values = values
            .iter()
            .map(|(k, v)| fs_kernel_interfaces::module::Value::new(k, v))
            .collect();
        let mut page = Page::default();
        page.records = vec![view];
        page
    }

    fn account() -> Reference {
        Reference::parse(ACCOUNT).unwrap()
    }

    #[test]
    fn a_name_is_taken_only_from_the_record_of_the_account_asked_for() {
        let named = page(ACCOUNT, &[("name", " Mia ")]);
        assert_eq!(name_in(&named, &account()).as_deref(), Some("Mia"));
        let other = page("urn:uuid:other", &[("name", "Mia")]);
        assert_eq!(name_in(&other, &account()), None);
        let blank = page(ACCOUNT, &[("name", "  ")]);
        assert_eq!(name_in(&blank, &account()), None);
        assert_eq!(name_in(&Page::default(), &account()), None);
        let mut two = named.clone();
        two.records.extend(named.records);
        assert_eq!(name_in(&two, &account()), None, "one record, never a pick");
    }

    #[test]
    fn facts_are_parsed_once_and_a_wrong_answer_is_a_route_down_never_a_guess() {
        let id = facts_id(&account());
        let no = encode(&PersonFactsAnswer::until_seat_rule(Answer::No));
        let good = page(&id, &[("facts", &no)]);
        let facts = facts_in(&good, &account()).unwrap().unwrap();
        assert_eq!(facts.agent(), Answer::No);
        let garbage = page(&id, &[("facts", "agent=maybe supervised=no")]);
        assert_eq!(facts_in(&garbage, &account()), Err(RouteDown));
        let missing = page(&id, &[("other", &no)]);
        assert_eq!(facts_in(&missing, &account()), Err(RouteDown));
        // the record of another account, or no record: unknown (the store reads that as "may not")
        let other = page("facts:urn:uuid:other", &[("facts", &no)]);
        assert_eq!(facts_in(&other, &account()), Ok(None));
        assert_eq!(facts_in(&Page::default(), &account()), Ok(None));
    }
}
