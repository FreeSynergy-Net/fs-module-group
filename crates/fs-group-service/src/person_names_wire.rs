//! The wire of the NARROW names client: what `people.names.get` and `people.names.find` of the module person answer, parsed ONCE
//! at this edge into closed objects. The one file to swap when the shared parser lands.
//!
//! Pattern: Adapter (text at the edge -> objects; parse, don't validate). Grammar (decided with the person side): the answer text
//! is lines, each `key=value` (a display name has spaces, so a line, not a space, ends a value). `get`: `person=<ref>`,
//! `name=<display name>`, `agent=<yes|no|unknown>`. `find`: repeated rows that each start with `person=<ref>` followed by
//! `name=<display name>` (NO `agent`), and `cursor=<opaque>` once (absent = last page). Every other key is ignored: this client
//! never reads `supervised` or any other fact. FAIL CLOSED: the agent word is [`Answer::Yes`] / [`Answer::No`] only for exactly
//! `yes` / `no`; `unknown`, a missing, empty, malformed or DUPLICATE `agent` is [`Answer::Open`], never a human. An answer without
//! a usable `person` and `name` (or for another person) is no answer at all. Deviation: none.
//! CARD: replace by the shared parser of fs-kernel-interfaces `PersonNamesAnswer` / `PersonNamesPage` when released.

use fs_kernel_interfaces::object::Answer;
use fs_types::{BasicValue as _, Reference};

/// The read command that answers the display name and the human/AI mark of ONE person (param `ref`).
pub const COMMAND_NAMES_GET: &str = "people.names.get";
/// The read command that answers a page of display names (params `text`, `limit`, `cursor`).
pub const COMMAND_NAMES_FIND: &str = "people.names.find";

/// The display name of a person, as the module person says it (never stored by this module).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DisplayName(String);

impl DisplayName {
    /// The name text; `None` for a blank one.
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        (!text.is_empty()).then(|| Self(text.to_owned()))
    }

    /// The text to show.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// The opaque place of the next page of `people.names.find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageCursor(String);

impl PageCursor {
    /// The text to send back as the param `cursor`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// The answer of `people.names.get`: who, what name, and the human/AI mark as a three-way answer (no `supervised`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonNamesAnswer {
    /// The person the answer is about.
    pub person: Reference,
    /// Her display name.
    pub name: DisplayName,
    /// `Yes`: an AI, `No`: a human, `Open`: not said (read as "not a known human").
    pub agent: Answer,
}

/// One row of `people.names.find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonName {
    /// The person.
    pub person: Reference,
    /// Her display name.
    pub name: DisplayName,
}

/// A page of `people.names.find`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonNamesPage {
    /// The rows of this page.
    pub rows: Vec<PersonName>,
    /// Where the next page starts; `None` on the last page.
    pub next: Option<PageCursor>,
}

/// The `key=value` lines of an answer (a line without `=` is not a field and is dropped).
fn fields(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(|line| line.trim_end_matches('\r').split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
}

fn reference(text: &str) -> Option<Reference> {
    Reference::parse(text).ok()
}

/// The mark from the values of all `agent` fields: exactly one field, exactly `yes` or `no`; everything else is `Open`.
fn agent_of(values: &[&str]) -> Answer {
    match values {
        ["yes"] => Answer::Yes,
        ["no"] => Answer::No,
        _ => Answer::Open,
    }
}

impl PersonNamesAnswer {
    /// Parse the text of a `people.names.get` answer asked for `asked`.
    ///
    /// `None` where it is no answer for `asked`: no or a repeated `person` / `name`, a `person` that is not `asked`, a blank name.
    #[must_use]
    pub fn parse(text: &str, asked: &Reference) -> Option<Self> {
        let (mut person, mut name, mut agents) = (Vec::new(), Vec::new(), Vec::new());
        for (key, value) in fields(text) {
            match key {
                "person" => person.push(value),
                "name" => name.push(value),
                "agent" => agents.push(value),
                _ => {}
            }
        }
        let ([person], [name]) = (person.as_slice(), name.as_slice()) else {
            return None;
        };
        let person = reference(person).filter(|p| p == asked)?;
        Some(Self {
            person,
            name: DisplayName::parse(name)?,
            agent: agent_of(&agents),
        })
    }
}

impl PersonNamesPage {
    /// Parse the text of a `people.names.find` answer.
    ///
    /// `None` for a malformed page: a `name` before any `person`, a row without or with two names, a bad reference, two cursors.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let mut rows: Vec<(Reference, Option<DisplayName>)> = Vec::new();
        let mut next = None;
        let mut cursors = 0_u8;
        for (key, value) in fields(text) {
            match key {
                "person" => rows.push((reference(value)?, None)),
                "name" => {
                    let row = rows.last_mut().filter(|r| r.1.is_none())?;
                    row.1 = Some(DisplayName::parse(value)?);
                }
                "cursor" => {
                    cursors = cursors.saturating_add(1);
                    next = (!value.is_empty()).then(|| PageCursor(value.to_owned()));
                }
                _ => {}
            }
        }
        if cursors > 1 {
            return None;
        }
        let rows = rows
            .into_iter()
            .map(|(person, name)| name.map(|name| PersonName { person, name }))
            .collect::<Option<Vec<_>>>()?;
        Some(Self { rows, next })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "urn:uuid:01a2728d-09e7-778a-bb28-93da3d82e57c";
    const B: &str = "urn:uuid:01a2728d-09e7-778a-bb28-93da3d82e57d";

    fn asked() -> Reference {
        Reference::parse(A).unwrap()
    }

    fn get(extra: &str) -> Option<PersonNamesAnswer> {
        PersonNamesAnswer::parse(&format!("person={A}\nname=Mia Owner\n{extra}"), &asked())
    }

    #[test]
    fn the_agent_word_yes_and_no_are_the_only_clear_answers() {
        assert_eq!(get("agent=yes").unwrap().agent, Answer::Yes);
        assert_eq!(get("agent=no").unwrap().agent, Answer::No);
        assert_eq!(get("agent=no\r\n").unwrap().agent, Answer::No);
        let named = get("agent=no").unwrap();
        assert_eq!(named.name.text(), "Mia Owner");
        assert_eq!(named.person, asked());
    }

    #[test]
    fn everything_but_a_clear_yes_or_no_is_open_never_a_human() {
        for bad in [
            "agent=unknown",
            "agent=",
            "agent=NO",
            "agent=No",
            "agent=true",
            "agent=false",
            "agent=0",
            "agent=no no",
            "agent=garbage",
            "agent",
            "",
            "supervised=no",
        ] {
            assert_eq!(get(bad).unwrap().agent, Answer::Open, "{bad:?}");
        }
    }

    #[test]
    fn a_repeated_agent_field_is_open_even_if_both_say_no() {
        assert_eq!(get("agent=no\nagent=no").unwrap().agent, Answer::Open);
        assert_eq!(get("agent=no\nagent=yes").unwrap().agent, Answer::Open);
    }

    #[test]
    fn other_fields_are_ignored_and_never_read() {
        let extra = get("supervised=yes\nagent=no\nrole=admin\nemail=x@y");
        assert_eq!(extra.unwrap().agent, Answer::No);
        // a `supervised` word never changes the mark
        assert_eq!(get("supervised=no").unwrap().agent, Answer::Open);
    }

    #[test]
    fn an_answer_without_a_usable_person_and_name_is_no_answer() {
        let ask = asked();
        for bad in [
            String::new(),
            "garbage".to_owned(),
            format!("person={A}\nagent=no"),
            "name=Mia\nagent=no".to_owned(),
            format!("person={A}\nname=\nagent=no"),
            format!("person={A}\nname=  \nagent=no"),
            format!("person={A}\nname=Mia\nname=Mo\nagent=no"),
            format!("person={A}\nperson={A}\nname=Mia\nagent=no"),
            format!("person={B}\nname=Mia\nagent=no"),
            "person=not a reference\nname=Mia\nagent=no".to_owned(),
        ] {
            assert_eq!(PersonNamesAnswer::parse(&bad, &ask), None, "{bad:?}");
        }
    }

    #[test]
    fn a_page_has_rows_and_a_cursor_and_no_agent() {
        let text =
            format!("person={A}\nname=Mia Owner\nperson={B}\nname=Noa\nagent=yes\ncursor=abc 1\n");
        let page = PersonNamesPage::parse(&text).unwrap();
        assert_eq!(page.rows.len(), 2);
        assert_eq!(page.rows[0].name.text(), "Mia Owner");
        assert_eq!(page.rows[1].person, Reference::parse(B).unwrap());
        assert_eq!(page.next.unwrap().text(), "abc 1");
        let last = PersonNamesPage::parse(&format!("person={A}\nname=Mia\n")).unwrap();
        assert_eq!(last.next, None);
        assert_eq!(PersonNamesPage::parse("").unwrap().rows.len(), 0);
    }

    #[test]
    fn a_malformed_page_is_no_page() {
        for bad in [
            format!("name=Mia\nperson={A}"),
            format!("person={A}"),
            format!("person={A}\nname=Mia\nname=Mo"),
            "person=junk\nname=Mia".to_owned(),
            format!("person={A}\nname=Mia\ncursor=a\ncursor=b"),
            format!("person={A}\nname= "),
        ] {
            assert_eq!(PersonNamesPage::parse(&bad), None, "{bad:?}");
        }
    }
}
