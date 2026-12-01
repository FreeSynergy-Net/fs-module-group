//! `fs-group-service --sample` as the BINARY: it starts on its own socket, answers, offers no write and ends on `Control.stop`.
//!
//! Pattern: Smoke test (given the shipped binary, when it is started with `--sample`, then it answers `hello` and the sample groups, and refuses to write).
#![cfg(unix)]

mod wire;

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tokio::task::LocalSet;
use wire::{Wire, field, wait_up};

const BIN: &str = env!("CARGO_BIN_EXE_fs-group-service");

#[test]
fn the_sample_starts_answers_read_only_and_stops() {
    let d = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let socket = d.path().join("s.sock");
    let mut child = Command::new(BIN)
        .args(["serve", "--sample", "--socket"])
        .arg(&socket)
        .arg("--data")
        .arg(d.path().join("data"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    LocalSet::new().block_on(&runtime, async {
        wait_up(&socket).await;
        let wire = Wire::open(&socket).await;
        let rows = wire.page("rows@1.0.0", "groups").await;
        assert!(!rows.is_empty(), "the sample has groups");
        assert!(rows.iter().all(|r| field(r, "name").is_some()), "{rows:?}");
        let made = wire.invoke("group.create", "", &[("name", "New")]).await;
        assert!(made.failed, "the sample is read only: {made:?}");
        assert_eq!(wire.page("rows@1.0.0", "groups").await.len(), rows.len());
        fs_rpc::stop_server(&socket).await.unwrap();
    });
    let until = Instant::now() + Duration::from_secs(10);
    let ended = loop {
        if child.try_wait().unwrap().is_some() {
            break true;
        }
        if Instant::now() > until {
            break false;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !ended {
        let _ = child.kill();
    }
    assert!(ended, "the sample service did not end on Control.stop");
}
