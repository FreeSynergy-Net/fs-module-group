//! The text a command answer or a record value carries for `person.facts`: lowercase hex of ONE capnp message of the schema struct
//! `PersonFactsAnswer` (`people.capnp`), read and written through `facts_wire` of `fs-kernel-person-directory`.
//!
//! Pattern: Adapter (the typed [`PersonFactsAnswer`] <-> the text slot of a command answer), at the outer edge only.
//! Deviation: the contract has no typed answer slot for a command yet, so the module person sends the message as hex in
//! `WriteResult.text` (its own stand-in, card in its CHECKLIST); this is the same carrier, not the old `agent=.. supervised=..`
//! text. FAIL CLOSED: anything that is not such a message (odd length, not hex, not a message, a word outside `FactState`) is `None`.

use std::fmt::Write as _;

use fs_kernel_interfaces::people_capnp::person_facts_answer;
use fs_kernel_person_directory::PersonFactsAnswer;
use fs_kernel_person_directory::facts_wire;

/// The answer as the text a command answer or a record value carries.
#[must_use]
pub fn encode(answer: &PersonFactsAnswer) -> String {
    let mut message = capnp::message::Builder::new_default();
    facts_wire::encode(
        answer,
        message.init_root::<person_facts_answer::Builder<'_>>(),
    );
    let bytes = capnp::serialize::write_message_to_words(&message);
    bytes.iter().fold(String::new(), |mut hex, b| {
        // writing into a String cannot fail
        let _ = write!(hex, "{b:02x}");
        hex
    })
}

/// The answer of a text made by [`encode`]; `None` for anything else (never an answer by guess).
#[must_use]
pub fn decode(text: &str) -> Option<PersonFactsAnswer> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect();
    let bytes = bytes?;
    let message = capnp::serialize::read_message_from_flat_slice(
        &mut bytes.as_slice(),
        capnp::message::ReaderOptions::new(),
    )
    .ok()?;
    let root = message.get_root::<person_facts_answer::Reader<'_>>().ok()?;
    facts_wire::decode(root).ok()
}

#[cfg(test)]
mod tests {
    use fs_kernel_interfaces::decision::Answer;

    use super::*;

    #[test]
    fn the_answer_round_trips_and_garbage_is_refused() {
        for agent in [Answer::Yes, Answer::No, Answer::Open] {
            let one = PersonFactsAnswer::until_seat_rule(agent);
            assert_eq!(decode(&encode(&one)), Some(one));
        }
        for bad in ["", "zz", "abc", "maybe", "agent=no supervised=unknown"] {
            assert_eq!(decode(bad), None, "{bad:?}");
        }
    }
}
