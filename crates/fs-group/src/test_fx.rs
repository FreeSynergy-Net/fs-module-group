//! The fixture of the unit tests inside the crate (the ones that need the crate-private store): a `LocalGroups` in memory with a clock
//! the test moves.
//!
//! Pattern: Test fixture (one place makes the provider, the asking person and the clock).

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::AtomicI64;

use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{GroupDraft, NestingMode, Visibility};

use crate::{Clock, LocalGroups};

pub(crate) struct Fx {
    pub(crate) groups: LocalGroups,
    pub(crate) people: Arc<FakePeople>,
    pub(crate) now: Arc<AtomicI64>,
    pub(crate) me: PersonRef,
}

impl Fx {
    pub(crate) async fn new() -> Self {
        let now = Arc::new(AtomicI64::new(1_700_000_000_000));
        let people = Arc::new(FakePeople::new());
        let me = people.human("Mia Owner");
        let groups = LocalGroups::open(
            ":memory:",
            me.clone(),
            Clock::from_counter(now.clone()),
            people.clone(),
            people.clone(),
        )
        .await
        .expect("open the store")
        .with_people(people.clone());
        Self {
            groups,
            people,
            now,
            me,
        }
    }

    pub(crate) fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(crate) fn draft(name: &str) -> GroupDraft {
    GroupDraft {
        name: name.to_owned(),
        kind: None,
        description: None,
        default_mode: NestingMode::BottomUp,
        visibility: Visibility::Everyone,
        sensitive: false,
        mirror: false,
    }
}
