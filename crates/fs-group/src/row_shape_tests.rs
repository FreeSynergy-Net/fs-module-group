//! The stored shape of a membership and a group: an AS2 `Relationship` object in the form of W3C `org:Membership` (agent =
//! `person_id`, organisation = `grp`, role = `role`, `memberDuring` = `since` .. `until`). The contract's conformance rules do not
//! look at storage, so these cases look at the rows. They live inside the crate because the raw read of the store is
//! `pub(crate)`: no linking crate can run SQL on it.
//!
//! Pattern: Table-driven test (given a stored row, when it is read back, then its AS2 shape holds).

#![allow(clippy::many_single_char_names)]

use std::sync::Arc;
use std::sync::atomic::AtomicI64;

use fs_group_directory::FakePeople;
use fs_group_directory::groups::shared::{BasicValue, PersonRef};
use fs_group_directory::groups::{
    GroupDraft, GroupMemberships, GroupRecords, MemberFilter, NestingMode, Visibility, role_owner,
};
use turso::Value;

use crate::codec::id_value;
use crate::{Clock, LocalGroups};

struct Fx {
    groups: LocalGroups,
    people: Arc<FakePeople>,
    now: Arc<AtomicI64>,
    me: PersonRef,
}

impl Fx {
    async fn new() -> Self {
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

    fn advance(&self, ms: i64) {
        self.now.fetch_add(ms, std::sync::atomic::Ordering::SeqCst);
    }
}

fn draft(name: &str) -> GroupDraft {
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

#[test]
fn the_constants_name_the_org_membership_form() {
    assert_eq!(crate::as2::MEMBERSHIP_TYPE, "Relationship");
    assert_eq!(crate::as2::ORG_MEMBERSHIP, "org:Membership");
    assert_eq!(crate::as2::GROUP_TYPE, "Group");
}

#[tokio::test]
async fn every_membership_is_a_relationship_object_with_its_own_envelope() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia");
    let m = fx.groups.add_member(g.id, &p, None).await.unwrap();
    let owner = first(&fx, g.id).await;
    let c = fx.groups.store().read().await;
    for id in [m.id, owner] {
        let rows = c
            .query("SELECT type FROM objects WHERE id = ?", vec![id_value(id)])
            .await
            .unwrap();
        assert!(matches!(&rows[0][0], Value::Text(t) if t == crate::as2::MEMBERSHIP_TYPE));
    }
}

async fn first(
    fx: &Fx,
    g: fs_group_directory::groups::shared::ObjectId,
) -> fs_group_directory::groups::shared::ObjectId {
    fx.groups
        .members(g, MemberFilter::Current, None, 5)
        .await
        .unwrap()
        .items[0]
        .id
}

#[tokio::test]
async fn the_row_holds_agent_organisation_role_and_period_and_no_name() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia Unique-Name");
    let m = fx.groups.add_member(g.id, &p, None).await.unwrap();
    fx.advance(1000);
    fx.groups.remove_member(m.id, m.revision).await.unwrap();
    let c = fx.groups.store().read().await;
    let rows = c
        .query(
            "SELECT person_id, person_art, grp, role, since, until, sequence FROM group_membership WHERE id = ?",
            vec![id_value(m.id)],
        )
        .await
        .unwrap();
    let r = &rows[0];
    assert!(matches!(&r[0], Value::Text(t) if *t == p.id.canonical()));
    assert!(matches!(&r[1], Value::Text(t) if t == "person"));
    assert!(matches!(&r[2], Value::Text(t) if *t == fs_objects::v5::codec::id_text(g.id)));
    assert!(matches!(&r[3], Value::Null), "no role is NULL, not a word");
    assert!(matches!((&r[4], &r[5]), (Value::Integer(s), Value::Integer(u)) if u - s == 1000));
    // A display name is never stored: no text column of any membership row holds it.
    let all = c
        .query("SELECT * FROM group_membership", vec![])
        .await
        .unwrap();
    assert!(
        all.iter()
            .flatten()
            .all(|v| !matches!(v, Value::Text(t) if t.contains("Unique-Name")))
    );
}

#[tokio::test]
async fn the_first_owner_row_carries_the_owner_role_and_number_one() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let c = fx.groups.store().read().await;
    let rows = c
        .query(
            "SELECT role, sequence FROM group_membership WHERE grp = ?",
            vec![id_value(g.id)],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert!(matches!(&rows[0][0], Value::Text(t) if *t == role_owner().0.canonical()));
    assert!(matches!(&rows[0][1], Value::Integer(1)));
}

#[tokio::test]
async fn the_asker_is_the_first_owner_row_and_a_current_membership_has_no_end() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert_eq!(g.created_by, fx.me);
    let rows = fx
        .groups
        .store()
        .read()
        .await
        .query(
            "SELECT person_id, role, until FROM group_membership WHERE grp = ?",
            vec![id_value(g.id)],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 1, "exactly the owner");
    assert!(matches!(&rows[0][0], Value::Text(t) if *t == fx.me.id.canonical()));
    assert!(matches!(&rows[0][2], Value::Null));
}

#[tokio::test]
async fn a_group_is_an_as2_group_object() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let rows = fx
        .groups
        .store()
        .read()
        .await
        .query(
            "SELECT type FROM objects WHERE id = ?",
            vec![id_value(g.id)],
        )
        .await
        .unwrap();
    assert!(matches!(&rows[0][0], Value::Text(t) if t == crate::as2::GROUP_TYPE));
}

#[tokio::test]
async fn a_membership_number_is_unique_in_its_group() {
    let fx = Fx::new().await;
    fx.groups.create(draft("Chor")).await.unwrap();
    let rows = fx
        .groups
        .store()
        .read()
        .await
        .query(
            "SELECT count(*) FROM sqlite_master WHERE type = 'index' AND name = 'group_membership_sequence' AND sql LIKE '%UNIQUE%'",
            vec![],
        )
        .await
        .unwrap();
    assert!(matches!(rows[0][0], Value::Integer(1)), "{:?}", rows[0]);
}
