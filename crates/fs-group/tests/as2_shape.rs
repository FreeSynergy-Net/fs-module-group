//! The stored shape of a membership: an AS2 `Relationship` object in the form of W3C `org:Membership` (agent = `person_id`,
//! organisation = `grp`, role = `role`, `memberDuring` = `since` .. `until`). The contract's conformance rules do not look
//! at storage, so these cases look at the rows (they replace the shape cases of the old `fs-groups-core` tests, written
//! anew against the contract's types).
//!
//! Pattern: Table-driven test (given a stored membership, when the row is read back, then its AS2 and org:Membership shape holds).

// Short names for the group, person, membership and connection of a case read better than long ones.
#![allow(clippy::many_single_char_names)]

mod common;

use common::{Fx, draft};
use fs_group::codec::id_value;
use fs_group_directory::groups::shared::BasicValue;
use fs_group_directory::groups::{GroupMemberships, GroupRecords, MemberFilter, role_owner};
use turso::Value;

#[test]
fn the_constants_name_the_org_membership_form() {
    assert_eq!(fs_group::as2::MEMBERSHIP_TYPE, "Relationship");
    assert_eq!(fs_group::as2::ORG_MEMBERSHIP, "org:Membership");
    assert_eq!(fs_group::as2::GROUP_TYPE, "Group");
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
        assert!(matches!(&rows[0][0], Value::Text(t) if t == fs_group::as2::MEMBERSHIP_TYPE));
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
