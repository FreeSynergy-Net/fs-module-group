//! Where the service of the module person is, and how a question reaches it (shared by the names and the facts adapter).
//!
//! Pattern: Proxy support (one connection object for two adapters) – the place is DATA (socket and program file), built once from
//! the system place of the person module; the group service needs it and does not start without it ([`PersonPlace::required`]).
//! Deviation: the capnp client is bound to one thread, the ports are `Send + Sync`, so every question runs on a thread and
//! runtime of its own ([`ask_blocking`]); a group has human-sized member lists.

use std::ffi::OsStr;
use std::future::Future;
use std::path::{Path, PathBuf};

use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_rpc::{CommandStarter, Expected, Single, SingleTimes, ensure_single};

const SERVICE_PROGRAM: &str = "fs-person-service";

/// The setting a start without the place of the module person names in its refusal.
pub const PLACE_SETTING: &str = "XDG_RUNTIME_DIR (the socket of the module person is `$XDG_RUNTIME_DIR/freesynergy/person.sock`) and an absolute path of this program (the person service is started from next to it or from /usr/bin)";

/// The service of the module person: its socket, and the program file it is started from if none runs.
#[derive(Clone)]
pub struct PersonPlace {
    socket: PathBuf,
    program: PathBuf,
    times: SingleTimes,
}

impl PersonPlace {
    /// The service on `socket`, started from the program file `program` if none runs.
    #[must_use]
    pub fn new(socket: impl Into<PathBuf>, program: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
            program: program.into(),
            times: SingleTimes::default(),
        }
    }

    /// Other limits for getting the service (a test makes them short).
    #[must_use]
    pub fn with_times(mut self, times: SingleTimes) -> Self {
        self.times = times;
        self
    }

    /// The usual place: the socket of the module person and its program next to `running` or in `/usr/bin`. `None` if the system
    /// has no place for the socket or `running` is not an absolute path.
    #[must_use]
    pub fn standard(running: &Path) -> Option<Self> {
        Some(Self::new(
            fs_rpc::default_socket(fs_person_service::PROGRAM)?,
            fs_person_service::service_program(running)?,
        ))
    }

    /// [`standard`](Self::standard), or the words that refuse the start and name the missing setting.
    ///
    /// # Errors
    /// The place is not known.
    pub fn required(running: &Path) -> Result<Self, String> {
        Self::standard(running).ok_or_else(|| {
            format!("the place of the module person is not known: set {PLACE_SETTING}; the group service does not start without it")
        })
    }

    /// Get (or start) the one service of the module person and connect to it. Keep the answer while you use its client.
    pub(crate) async fn connect(&self) -> Result<Single<form_source::Client>, String> {
        let args: Vec<&OsStr> = vec![
            "serve".as_ref(),
            "--socket".as_ref(),
            self.socket.as_os_str(),
        ];
        let starter = CommandStarter::new(&self.program, args);
        let expected = Expected::new("").with_program(SERVICE_PROGRAM);
        ensure_single::<form_source::Client>(
            &self.socket,
            &expected,
            &starter,
            &self.times,
            Some(&self.program),
        )
        .await
        .map_err(|e| format!("{e:?}"))
    }
}

/// Run `make()` (a question to the person service) on a thread and runtime of its own; a panic of that thread is an error.
pub(crate) fn ask_blocking<T: Send, F: Future<Output = Result<T, String>>>(
    make: impl FnOnce() -> F + Send,
) -> Result<T, String> {
    std::thread::scope(|s| {
        s.spawn(|| {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| format!("runtime: {e}"))?;
            tokio::task::LocalSet::new().block_on(&runtime, make())
        })
        .join()
        .unwrap_or_else(|_| Err("the reading thread panicked".to_owned()))
    })
}
