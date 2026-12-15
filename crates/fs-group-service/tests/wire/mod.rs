//! Shared by the end-to-end tests: the REAL service of the module person (in this process) and the REAL binary of this module (a
//! child process, started as the system starts it: socket, data folder and the owner come from `XDG_*`), and a client that speaks
//! fs-rpc to them (one `invoke`, one `page`).
//!
//! Pattern: Test fixture (RAII) – `Services` starts both on sockets in a temporary folder and stops them with `Control.stop`, waiting
//! for their END before the folder goes. Deviation: fs-rpc keeps the request to stop once per PROCESS, so only ONE service may run in
//! the process of a test (the person); the group service is the child process, as it is in the system.
#![cfg(unix)]
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
pub mod fake_person;

use fs_rpc::{OsUserIsPerson, ServerIdentity, Serving, Start, run_until_signal_serving};

const GROUP_BIN: &str = env!("CARGO_BIN_EXE_fs-group-service");

/// The services of one test.
pub struct Services {
    pub person: PathBuf,
    pub group: PathBuf,
    person_thread: Option<JoinHandle<i32>>,
    child: Child,
}

/// The person module as its binary composes it (the library has no `serve`): the exit code 0 after `Control.stop`.
fn spawn_person(socket: PathBuf, data: PathBuf) -> JoinHandle<i32> {
    std::thread::spawn(move || {
        let serving = Serving::new(ServerIdentity::new("fs-person-service", "0.4.0"));
        let start = Start::new(data, OsUserIsPerson).with_serving(&serving);
        let served = run_until_signal_serving(&socket, serving, || async move {
            fs_person_service::build(&start).await
        });
        i32::from(served.is_err())
    })
}

/// The "me" of the person module (no name yet), put into its store BEFORE the first start: since person 0.7.0 a start never births
/// "me" (only the first act of the person does, saying `core.human`), so a test that needs the owner of the installation makes the anchor itself.
pub async fn seed_me(data: &Path) {
    std::fs::create_dir_all(data).unwrap();
    std::fs::set_permissions(data, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let store = fs_objects::TursoStore::open(data.join("objects.db"))
        .await
        .unwrap();
    let anchor = fs_person::Anchor::new().stating(fs_person::ActorKind::Human);
    fs_person::MeRepo::create_me_as(&fs_person::PersonStore(store), anchor)
        .await
        .unwrap();
}

/// Block until the service on `socket` answers `hello`.
pub async fn wait_up(socket: &Path) {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        match fs_rpc::connect::<form_source::Client>(socket).await {
            Ok(c) => {
                c.client.hello_request().send().promise.await.unwrap();
                return;
            }
            Err(e) => assert!(
                Instant::now() < until,
                "no service on {}: {e}",
                socket.display()
            ),
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

impl Services {
    /// The person service (its "me" is born at its first start), then the group binary, which asks it for "me" and for names.
    pub async fn start(dir: &Path) -> Self {
        let run = dir.join("run");
        let sockets = run.join("freesynergy");
        std::fs::create_dir_all(&sockets).unwrap();
        std::fs::set_permissions(&run, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .unwrap();
        let person = sockets.join("person.sock");
        let group = sockets.join("group.sock");
        seed_me(&dir.join("person-data")).await;
        let person_thread = spawn_person(person.clone(), dir.join("person-data"));
        wait_up(&person).await;
        let child = Command::new(GROUP_BIN)
            .env("XDG_RUNTIME_DIR", &run)
            .env("XDG_DATA_HOME", dir.join("data"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut me = Self {
            person,
            group,
            person_thread: Some(person_thread),
            child,
        };
        wait_up(&me.group.clone()).await;
        me.child.try_wait().unwrap();
        me
    }

    /// Stop both services from inside the runtime that held the clients (drop the `Wire`s first) and wait for their end.
    pub async fn stop(mut self) {
        tokio::time::sleep(Duration::from_millis(100)).await;
        fs_rpc::stop_server(&self.group).await.unwrap();
        let until = Instant::now() + Duration::from_secs(15);
        let group_ended = loop {
            if self.child.try_wait().unwrap().is_some() {
                break true;
            }
            if Instant::now() > until {
                break false;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        };
        fs_rpc::stop_server(&self.person).await.unwrap();
        let person_code = self.person_thread.take().map(|t| t.join().unwrap_or(-1));
        assert!(group_ended, "the group service did not end on Control.stop");
        assert_eq!(
            person_code,
            Some(0),
            "the person service did not end cleanly"
        );
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        // Only reached when a test fails before `stop`: do not leave the child behind (the person thread ends with the process).
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// One answer of `invoke`.
#[derive(Debug)]
pub struct Answer {
    pub failed: bool,
    pub kind: String,
    pub record: String,
    pub text: String,
}

/// A connection to one service.
pub struct Wire(pub form_source::Client, pub Box<dyn std::any::Any>);

/// One record of a page: its id and its values by field name.
pub type Row = (String, Vec<(String, String)>);

pub fn field<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    row.1
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

impl Wire {
    pub async fn open(socket: &Path) -> Self {
        let c = fs_rpc::connect::<form_source::Client>(socket)
            .await
            .unwrap();
        Self(c.client.clone(), Box::new(c))
    }

    pub async fn invoke(&self, command: &str, record: &str, pairs: &[(&str, &str)]) -> Answer {
        let mut request = self.0.invoke_request();
        {
            let mut p = request.get();
            p.set_command(command);
            p.set_record(record);
            let mut args = p.init_args(u32::try_from(pairs.len()).unwrap());
            for (i, (k, v)) in pairs.iter().enumerate() {
                let mut a = args.reborrow().get(u32::try_from(i).unwrap());
                a.set_path(k);
                a.set_text(v);
            }
        }
        let answer = request.send().promise.await.unwrap();
        let answer = answer.get().unwrap();
        let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
        Answer {
            failed: answer.get_failed(),
            kind: text(answer.get_problem().unwrap().get_type()),
            record: text(answer.get_result().unwrap().get_record()),
            text: text(answer.get_result().unwrap().get_text()),
        }
    }

    /// `invoke` that also sends `expect` (the revision the caller saw): the wire call `invokeIf`.
    pub async fn invoke_if(
        &self,
        command: &str,
        record: &str,
        pairs: &[(&str, &str)],
        expect: &str,
    ) -> Answer {
        let mut request = self.0.invoke_if_request();
        {
            let mut p = request.get();
            p.set_command(command);
            p.set_record(record);
            p.set_expect(expect);
            let mut args = p.init_args(u32::try_from(pairs.len()).unwrap());
            for (i, (k, v)) in pairs.iter().enumerate() {
                let mut a = args.reborrow().get(u32::try_from(i).unwrap());
                a.set_path(k);
                a.set_text(v);
            }
        }
        let answer = request.send().promise.await.unwrap();
        let answer = answer.get().unwrap();
        let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
        Answer {
            failed: answer.get_failed(),
            kind: text(answer.get_problem().unwrap().get_type()),
            record: text(answer.get_result().unwrap().get_record()),
            text: text(answer.get_result().unwrap().get_text()),
        }
    }

    /// The revision of one record as a reader of `form` (with `scope` = the record) sees it.
    pub async fn revision_of(&self, form: &str, record: &str) -> String {
        let mut request = self.0.page_request();
        {
            let mut p = request.get();
            p.set_form(form);
            p.set_scope(record);
            p.set_limit(1);
            let _: cursor::Builder<'_> = p.init_cursor();
        }
        let answer = request.send().promise.await.unwrap();
        let page = answer.get().unwrap().get_page().unwrap();
        let rows = page.get_records().unwrap();
        assert_eq!(rows.len(), 1, "one record");
        rows.get(0).get_revision().unwrap().to_string().unwrap()
    }

    pub async fn page(&self, form: &str, scope: &str) -> Vec<Row> {
        let mut request = self.0.page_request();
        {
            let mut p = request.get();
            p.set_form(form);
            p.set_scope(scope);
            p.set_limit(100);
            let _: cursor::Builder<'_> = p.init_cursor();
        }
        let answer = request.send().promise.await.unwrap();
        let page = answer.get().unwrap().get_page().unwrap();
        let mut rows = Vec::new();
        for r in page.get_records().unwrap() {
            let values = r
                .get_values()
                .unwrap()
                .iter()
                .map(|v| {
                    (
                        v.get_path().unwrap().to_string().unwrap(),
                        v.get_text().unwrap().to_string().unwrap(),
                    )
                })
                .collect();
            rows.push((r.get_id().unwrap().to_string().unwrap(), values));
        }
        rows
    }
}
