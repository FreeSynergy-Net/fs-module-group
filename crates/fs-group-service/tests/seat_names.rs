//! The group asks the module person for names AS ITS SEAT: the standing profile `seat.group` of the person's shipped door data must
//! list `people.names.get` and `people.names.find`; a group without that entry is refused (the person module narrows both keys to
//! the owner, the listed module seats and a run whose profile lists them).
//!
//! Pattern: Contract test (the seat data of the person module against the program name and the commands this module sends). The
//! real door answering the group over a socket is `end_to_end.rs`; the door refusing a seat without the entry is the counter-proof of
//! the person module (`names_narrow`), this row holds the same fact for the data the group depends on.

use fs_group_service::{COMMAND_NAMES_FIND, COMMAND_NAMES_GET, PROGRAM};
use fs_kernel_interfaces::object::ProfileRef;
use fs_person_service::shipped_seats;
use fs_rpc::SeatProfiles;

/// The seat data of the person module with the two names keys taken out (what it was before the narrowing).
const WITHOUT_NAMES: &str = "[group]\ncommands = [\"person.facts\"]\n";

fn group_seat() -> ProfileRef {
    ProfileRef::named(&format!("seat.{PROGRAM}")).expect("the program name is a profile word")
}

#[test]
fn the_shipped_seat_of_the_group_lists_both_names_keys() {
    let seats = shipped_seats().unwrap();
    for key in [COMMAND_NAMES_GET, COMMAND_NAMES_FIND] {
        assert!(seats.lists(&group_seat(), key), "{key}");
    }
    // another module is not listed
    let other = ProfileRef::named("seat.other").unwrap();
    assert!(!seats.lists(&other, COMMAND_NAMES_GET));
}

#[test]
fn a_group_without_the_seat_entry_is_refused_for_both_names_keys() {
    let seats = SeatProfiles::from_toml(WITHOUT_NAMES).unwrap();
    for key in [COMMAND_NAMES_GET, COMMAND_NAMES_FIND] {
        assert!(!seats.lists(&group_seat(), key), "{key}");
    }
}
