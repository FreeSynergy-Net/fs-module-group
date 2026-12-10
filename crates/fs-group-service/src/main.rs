//! The program `fs-group-service`: the service of the group module. All of it is in the library.
//!
//! Pattern: Facade – one call, with the source of the local owner (`LocalOwner`, Strategy): the person "me" of the module `person`,
//! asked from its service, and the names and the human mark of people from the same service. Without that person, or without the
//! place of that service, the service does not start and says why on stderr (naming the setting); nothing is made up.

fn main() {
    let running = std::env::current_exe().unwrap_or_default();
    // The place of the module person is required: no silent fallback to a source that knows nobody.
    let place = match fs_group_service::PersonPlace::required(&running) {
        Ok(place) => place,
        Err(why) => {
            eprintln!("fs-group-service: {why}");
            std::process::exit(1);
        }
    };
    let owner = fs_group_service::person_owner(&running);
    let names = fs_group_service::person_names(&place);
    let facts: std::sync::Arc<dyn fs_group_directory::groups::PersonFacts> =
        std::sync::Arc::new(fs_group_service::PersonFactsClient::new(place));
    std::process::exit(fs_group_service::serve_command(
        std::env::args_os().skip(1),
        &*owner,
        &names,
        &facts,
    ));
}
