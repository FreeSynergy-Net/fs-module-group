//! The display name of a person, read from the module person when a row is shown (never stored).
//!
//! Pattern: Proxy + Adapter – `PersonNames` is the port `PersonDirectory` (contract `groups`) of this module over the SERVICE of
//! the module person: it asks the form `single-record@1.2.0` of that service with the id of the person as scope and takes the
//! `label` of the record. A module asks another module through its contract (it gets or starts its one service), it never reads
//! its store. Only `display` is answered; `find_by_address` and `propose` belong to the module person (not stage 1): they say
//! `Unavailable(People)`. Deviation: the capnp client is bound to one thread, the port is `Send + Sync`, so every question runs on a
//! thread and runtime of its own (as `PersonServiceOwner` does); a group has human-sized member lists.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use fs_group_directory::groups::shared::{BasicValue as _, PersonRef};
use fs_group_directory::groups::{Error, PersonDirectory, Result, Unreachable};
use fs_interfaces::common_capnp::cursor;
use fs_interfaces::formsource_capnp::form_source;
use fs_rpc::{CommandStarter, Expected, SingleTimes, ensure_single};

const SERVICE_PROGRAM: &str = "fs-person-service";
/// The form of one profile (`catalog/forms.json` of the module person declares it as `1.2.0`); its scope is the id of the profile.
const FORM_RECORD: &str = "single-record@1.2.0";

/// The names of people, asked from the service of the module person.
pub struct PersonNames {
    socket: PathBuf,
    program: PathBuf,
}

impl PersonNames {
    /// The service on `socket`, started from the program file `program` if none runs.
    #[must_use]
    pub fn new(socket: impl Into<PathBuf>, program: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
            program: program.into(),
        }
    }

    /// The usual place (as for the owner): the socket of the module person and its program next to `running` or in `/usr/bin`.
    /// `None` if the system has no place for the socket or `running` is not an absolute path.
    #[must_use]
    pub fn standard(running: &Path) -> Option<Self> {
        Some(Self::new(
            fs_rpc::default_socket(fs_person_service::PROGRAM)?,
            fs_person_service::service_program(running)?,
        ))
    }

    async fn ask(&self, id: &str) -> std::result::Result<Option<String>, String> {
        let args: Vec<&OsStr> = vec![
            "serve".as_ref(),
            "--socket".as_ref(),
            self.socket.as_os_str(),
        ];
        let starter = CommandStarter::new(&self.program, args);
        let expected = Expected::new("").with_program(SERVICE_PROGRAM);
        let single = ensure_single::<form_source::Client>(
            &self.socket,
            &expected,
            &starter,
            &SingleTimes::default(),
            Some(&self.program),
        )
        .await
        .map_err(|e| format!("{e:?}"))?;
        let mut request = single.connection.client.page_request();
        {
            let mut p = request.get();
            p.set_form(FORM_RECORD);
            p.set_scope(id);
            p.set_limit(1);
            let _: cursor::Builder<'_> = p.init_cursor();
        }
        let answer = request.send().promise.await.map_err(|e| e.to_string())?;
        let page = answer
            .get()
            .and_then(form_source::page_results::Reader::get_page)
            .map_err(|e| e.to_string())?;
        for record in page.get_records().map_err(|e| e.to_string())? {
            for value in record.get_values().map_err(|e| e.to_string())? {
                let path = value.get_path().map_err(|e| e.to_string())?;
                if path.to_str().is_ok_and(|p| p == "label") {
                    let text = value.get_text().map_err(|e| e.to_string())?;
                    return Ok(text.to_str().ok().map(str::to_owned));
                }
            }
        }
        Ok(None)
    }

    fn display_blocking(&self, id: &str) -> std::result::Result<Option<String>, String> {
        std::thread::scope(|s| {
            s.spawn(|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| format!("runtime: {e}"))?;
                tokio::task::LocalSet::new().block_on(&runtime, self.ask(id))
            })
            .join()
            .unwrap_or_else(|_| Err("the reading thread panicked".to_owned()))
        })
    }
}

#[async_trait]
impl PersonDirectory for PersonNames {
    async fn find_by_address(&self, _uri: &str) -> Result<Option<PersonRef>> {
        Err(Error::Unavailable(Unreachable::People))
    }

    async fn propose(&self, _display_hint: &str, _uri: &str) -> Result<PersonRef> {
        Err(Error::Unavailable(Unreachable::People))
    }

    /// The label of the profile; `None` where the module person does not know it. The address is not part of the label: `None`.
    async fn display(&self, person: &PersonRef) -> Result<Option<(String, Option<String>)>> {
        let id = person.id.canonical();
        let (socket, program) = (self.socket.clone(), self.program.clone());
        let found =
            tokio::task::spawn_blocking(move || Self::new(socket, program).display_blocking(&id))
                .await;
        match found {
            Ok(Ok(name)) => Ok(name.map(|n| (n, None))),
            _ => Err(Error::Unavailable(Unreachable::People)),
        }
    }
}

/// The names source of the shipped program that runs as `running` (an absolute path): the service of the module person on its
/// usual socket. Where the program cannot tell where that service is, every question is `Unavailable(People)`: nobody can be added
/// as a member then, and nothing is made up (the same as the owner).
#[must_use]
pub fn person_names(running: &Path) -> std::sync::Arc<dyn PersonDirectory> {
    match PersonNames::standard(running) {
        Some(names) => std::sync::Arc::new(names),
        None => std::sync::Arc::new(NoPlace),
    }
}

/// The program knows neither its own place nor a place for the socket: the module person cannot be asked.
struct NoPlace;

#[async_trait]
impl PersonDirectory for NoPlace {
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
