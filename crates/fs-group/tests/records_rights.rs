//! The right `Manage` on update, delete and restore (the contract's `Forbidden(Manage)`), the paging of a decomposed
//! name (cursor = stored order column), and the one-number-per-group guard of the memberships.
//!
//! Pattern: Test fixture cases (same provider and store, one handle per asking person via `as_actor`).

mod common;

use common::{Fx, draft};
use fs_group_directory::groups::{
    Error, GroupMemberships, GroupPatch, GroupQuery, GroupRecords, ParentFilter, Right,
    role_manager,
};
use fs_group_directory::person;
use turso::Value;

fn forbidden<T: std::fmt::Debug>(r: &Result<T, Error>) -> bool {
    matches!(
        *r,
        Err(Error::Forbidden {
            right: Right::Manage,
            ..
        })
    )
}

fn rename(name: &str) -> GroupPatch {
    GroupPatch {
        name: Some(name.to_owned()),
        kind: None,
        description: None,
        default_mode: None,
        visibility: None,
        sensitive: None,
        mirror: None,
    }
}

#[tokio::test]
async fn only_a_manager_or_owner_may_update_delete_and_restore() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let plain = fx.people.human("Mia Member");
    let boss = fx.people.human("Bo Manager");
    fx.groups.add_member(g.id, &plain, None).await.unwrap();
    let m = fx.groups.add_member(g.id, &boss, None).await.unwrap();
    fx.groups
        .set_role(m.id, m.revision, Some(&role_manager()))
        .await
        .unwrap();
    for who in [person(2), plain.clone()] {
        let g2 = fx.groups.as_actor(who);
        assert!(forbidden(&g2.update(g.id, g.revision, rename("Neu")).await));
        assert!(forbidden(&g2.delete(g.id, g.revision).await));
    }
    assert_eq!(fx.groups.get(g.id).await.unwrap().unwrap().name, "Chor");
    // A manager may rename, the owner may delete; then the outsider and the plain member may not restore.
    let by_boss = fx.groups.as_actor(boss.clone());
    let renamed = by_boss
        .update(g.id, g.revision, rename("Chor 2"))
        .await
        .unwrap();
    // A manager may not delete a group that has an owner.
    assert!(forbidden(&by_boss.delete(g.id, renamed.revision).await));
    fx.groups.delete(g.id, renamed.revision).await.unwrap();
    for who in [person(2), plain] {
        assert!(forbidden(&fx.groups.as_actor(who).restore(g.id).await));
    }
    assert!(by_boss.restore(g.id).await.is_ok());
}

#[tokio::test]
async fn a_decomposed_name_pages_without_skip_or_double() {
    let fx = Fx::new().await;
    // "Ä" once as one letter (NFC) and once as "A" plus a combining diaeresis (NFD), and neighbours around them.
    for n in ["Ab", "\u{c4}a", "A\u{308}b", "Zeta", "Acht"] {
        fx.groups.create(draft(n)).await.unwrap();
    }
    let q = GroupQuery {
        text: String::new(),
        parent: ParentFilter::Any,
        member: None,
        include_deleted: false,
    };
    let mut seen = Vec::new();
    let mut after = None;
    loop {
        let p = fx.groups.list(&q, after.as_ref(), 1).await.unwrap();
        seen.extend(p.items.iter().map(|s| s.id));
        match p.next {
            Some(n) => after = Some(n),
            None => break,
        }
    }
    let all = fx.groups.list(&q, None, 50).await.unwrap();
    assert_eq!(all.items.len(), 5);
    assert_eq!(
        seen,
        all.items.iter().map(|s| s.id).collect::<Vec<_>>(),
        "pages of one must give the same groups in the same order"
    );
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
