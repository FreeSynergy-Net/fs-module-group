//! The maker: what a program that links the module in gets of it.
//!
//! Pattern: Scenario test over the Abstract Factory `fs_rpc::Maker`.

use std::collections::BTreeSet;
use std::sync::Arc;

use fs_group_service::{GroupMaker, PROVIDER, build, maker};
use fs_kernel_group_directory::FakePeople;
use fs_rpc::{AllBots, Maker as _, Start};
use tokio::task::LocalSet;

fn current_thread() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn the_entry_point_makes_the_module_group_which_needs_person() {
    assert_eq!(maker().key(), PROVIDER);
    assert_eq!(maker().needs(), ["person"]);
}

/// The catalog of the maker is the installed folder byte for byte (the words are held by `packed_texts.rs`).
#[test]
fn the_catalog_of_the_maker_is_the_installed_one() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog");
    let installed: BTreeSet<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    let own = |name: &str| {
        let end = std::path::Path::new(name).extension();
        !end.is_some_and(|e| e == "mf2m" || e == "mf2b")
    };
    let compiled: BTreeSet<String> = GroupMaker
        .catalog()
        .iter()
        .filter(|f| own(f.name))
        .map(|f| f.name.to_owned())
        .collect();
    assert_eq!(compiled, installed);
    for file in GroupMaker.catalog().iter().filter(|f| own(f.name)) {
        let on_disk = std::fs::read(folder.join(file.name)).unwrap();
        assert!(on_disk == file.bytes, "{} differs", file.name);
    }
}

#[test]
fn without_an_owner_nothing_is_made_or_written() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let people = Arc::new(FakePeople::new());
    LocalSet::new().block_on(&current_thread(), async {
        let why = build(&Start::new(&data, AllBots), people.clone(), people)
            .await
            .err();
        assert_eq!(why.unwrap().kind(), std::io::ErrorKind::NotFound);
    });
    assert!(!data.exists());
}

#[test]
fn with_an_owner_the_store_is_made_in_the_data_folder() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let me = FakePeople::new().human("Mia Owner");
    LocalSet::new().block_on(&current_thread(), async {
        let start = Start::new(&data, AllBots).with_owner(me);
        assert!(maker().make(start).await.is_ok());
    });
    assert!(data.join("objects.db").exists());
}
