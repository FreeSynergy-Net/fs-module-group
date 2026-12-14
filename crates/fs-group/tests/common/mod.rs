//! Shared helpers of the tests: a `LocalGroups` in memory with a clock the test moves.
//!
//! Pattern: Test fixture (one place makes the provider, the asking person and the clock).

#![allow(dead_code)]

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use fs_group::{Clock, LocalGroups};
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{GroupDraft, NestingMode, RoleRef, Visibility};

/// 2023-11-14 22:13:20 UTC, a fixed start.
pub const START: i64 = 1_700_000_000_000;

pub struct Fx {
    pub groups: LocalGroups,
    pub people: Arc<FakePeople>,
    pub now: Arc<AtomicI64>,
    pub me: PersonRef,
    /// The roles of the role book of the fixture: a plain one and an admin one (the people fake is the book).
    pub roles: (RoleRef, RoleRef),
}

impl Fx {
    pub async fn new() -> Self {
        let now = Arc::new(AtomicI64::new(START));
        let people = Arc::new(FakePeople::new());
        let me = people.human("Mia Owner");
        let roles = (
            people.add_role("Zzconf plain", false),
            people.add_role("Zzconf admin", true),
        );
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
            roles,
        }
    }

    pub fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }
}

/// A plain draft with this name.
pub fn draft(name: &str) -> GroupDraft {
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

/// A group made by the asking person, plain, with this name.
pub async fn made(fx: &Fx, name: &str) -> fs_kernel_group_directory::groups::shared::ObjectId {
    use fs_kernel_group_directory::groups::GroupRecords as _;
    fx.groups.create(draft(name)).await.unwrap().id
}

pub mod fixture;
