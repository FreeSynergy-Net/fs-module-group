//! The program `fs-group-service`: the service of the group module. All of it is in the library.
//!
//! Pattern: Facade – one call, with the source of the local owner (`LocalOwner`, Strategy): the person "me" of the module `person`,
//! asked from its service, and the names of people from the same service. Without that person the service does not start and says
//! why on stderr; no owner is made up.

fn main() {
    let running = std::env::current_exe().unwrap_or_default();
    let owner = fs_group_service::person_owner(&running);
    let names = fs_group_service::person_names(&running);
    std::process::exit(fs_group_service::serve_command(
        std::env::args_os().skip(1),
        &*owner,
        &names,
    ));
}
