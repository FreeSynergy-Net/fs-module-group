//! Cases of `GroupRecords` that the contract's conformance does not check (they come from the old fs-groups-core tests):
//! empty and reserved names, name order and pages, text in the kind, trash and restore edges, the owner, the AS2 shape.
//!
//! Pattern: Scenario tests (given a store of groups, when names, pages, trash and restore are used, then the edge cases of the contract hold).

mod common;

use common::{Fx, draft};
use fs_group_directory::groups::shared::BasicValue;
use fs_group_directory::groups::shared::{Place, Revision};
use fs_group_directory::groups::{
    Error, Field, GroupPatch, GroupQuery, GroupRecords, ParentFilter, ProblemKind,
};
use fs_group_directory::validate::TRASH_MS;
use turso::Value;

fn query(text: &str) -> GroupQuery {
    GroupQuery {
        text: text.to_owned(),
        parent: ParentFilter::Any,
        member: None,
        include_deleted: false,
    }
}

fn problem(e: Option<Error>) -> Option<(Field, ProblemKind)> {
    match e {
        Some(Error::Invalid(p)) => p.into_iter().next().map(|p| (p.field, p.problem)),
        _ => None,
    }
}

#[tokio::test]
async fn an_empty_name_is_refused_and_nothing_is_written() {
    let fx = Fx::new().await;
    let e = fx.groups.create(draft("   ")).await.err();
    assert_eq!(problem(e), Some((Field::Name, ProblemKind::Empty)));
    let all = fx.groups.list(&query(""), None, 10).await.unwrap();
    assert!(all.items.is_empty(), "a refused create left a row");
}

#[tokio::test]
async fn the_reserved_name_and_mirror_with_sensitive_are_refused() {
    let fx = Fx::new().await;
    // Written with a variant on purpose: the contract folds case, spaces and full-width letters.
    let e = fx.groups.create(draft("Server-Operator")).await.err();
    assert_eq!(problem(e), Some((Field::Name, ProblemKind::ReservedName)));
    let mut d = draft("Secret");
    d.sensitive = true;
    d.mirror = true;
    let e = fx.groups.create(d).await.err();
    assert_eq!(
        problem(e),
        Some((Field::Mirror, ProblemKind::SensitiveNotMirrored))
    );
}

#[tokio::test]
async fn the_list_is_in_name_order_without_case_and_pages_by_cursor() {
    let fx = Fx::new().await;
    for n in ["banane", "Apfel", "cherry", "Dattel", "apfelkuchen"] {
        fx.groups.create(draft(n)).await.unwrap();
    }
    let mut names = Vec::new();
    let mut after: Option<Place> = None;
    let mut pages = 0;
    loop {
        let p = fx.groups.list(&query(""), after.as_ref(), 2).await.unwrap();
        names.extend(p.items.iter().map(|s| s.name.clone()));
        pages += 1;
        match p.next {
            Some(n) => after = Some(n),
            None => break,
        }
    }
    assert_eq!(
        names,
        ["Apfel", "apfelkuchen", "banane", "cherry", "Dattel"]
    );
    assert_eq!(pages, 3, "five groups, two per page");
}

#[tokio::test]
async fn the_text_is_found_in_the_kind_too() {
    let fx = Fx::new().await;
    let mut d = draft("Rudern");
    d.kind = Some("Verein".to_owned());
    let rowing = fx.groups.create(d).await.unwrap();
    fx.groups.create(draft("Chor")).await.unwrap();
    let hit = fx.groups.list(&query("verEIN"), None, 10).await.unwrap();
    assert_eq!(
        hit.items.iter().map(|s| s.id).collect::<Vec<_>>(),
        [rowing.id]
    );
}

#[tokio::test]
async fn the_asker_is_the_first_owner_and_the_summary_counts_her() {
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
            vec![fs_group::codec::id_value(g.id)],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 1, "exactly the owner");
    assert!(matches!(&rows[0][0], Value::Text(t) if *t == fx.me.id.canonical()));
    assert!(
        matches!(&rows[0][2], Value::Null),
        "a current membership has no end"
    );
}

#[tokio::test]
async fn delete_and_restore_edges() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert!(
        matches!(fx.groups.restore(g.id).await, Err(Error::NotRestorable(_))),
        "a living group is not restorable"
    );
    let stale = Revision(g.revision.0 + 5);
    assert!(matches!(
        fx.groups.delete(g.id, stale).await,
        Err(Error::Changed { .. })
    ));
    let gone = fx.groups.delete(g.id, g.revision).await.unwrap();
    assert_eq!(gone.restorable_until.millis(), common::START + TRASH_MS);
    assert!(
        matches!(
            fx.groups.delete(g.id, g.revision).await,
            Err(Error::NotFound(_))
        ),
        "a trashed group cannot be deleted again"
    );
    assert!(matches!(
        fx.groups
            .update(g.id, g.revision, GroupPatch::default())
            .await,
        Err(Error::NotFound(_))
    ));
    fx.advance(TRASH_MS + 1);
    assert!(
        matches!(fx.groups.restore(g.id).await, Err(Error::NotRestorable(_))),
        "after the period it stays away"
    );
}

#[tokio::test]
async fn restore_brings_back_the_same_group_with_a_new_revision() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    fx.groups.delete(g.id, g.revision).await.unwrap();
    let back = fx.groups.restore(g.id).await.unwrap();
    assert_eq!((back.id, back.name.as_str()), (g.id, "Chor"));
    assert!(back.revision > g.revision);
    assert_eq!(fx.groups.get(g.id).await.unwrap(), Some(back));
}

#[tokio::test]
async fn an_update_that_changes_nothing_writes_nothing() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let patch = GroupPatch {
        name: Some("Chor".to_owned()),
        ..GroupPatch::default()
    };
    let same = fx.groups.update(g.id, g.revision, patch).await.unwrap();
    assert_eq!(same.revision, g.revision);
    let clear = GroupPatch {
        description: Some(None),
        kind: Some(Some("Verein".to_owned())),
        ..GroupPatch::default()
    };
    let n = fx.groups.update(g.id, g.revision, clear).await.unwrap();
    assert_eq!(
        (n.kind.as_deref(), n.description.as_deref()),
        (Some("Verein"), None)
    );
}

#[tokio::test]
async fn get_by_reference_and_the_as2_type() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    assert_eq!(
        fx.groups.get_by_reference(&g.reference).await.unwrap(),
        Some(g.clone())
    );
    let other = fs_group_directory::reference_of(fs_group_directory::object_id(7));
    assert_eq!(fx.groups.get_by_reference(&other).await.unwrap(), None);
    let rows = fx
        .groups
        .store()
        .read()
        .await
        .query(
            "SELECT type FROM objects WHERE id = ?",
            vec![fs_group::codec::id_value(g.id)],
        )
        .await
        .unwrap();
    assert!(matches!(&rows[0][0], Value::Text(t) if t == fs_group::as2::GROUP_TYPE));
}

#[tokio::test]
async fn the_member_filter_and_the_member_count() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let mut q = query("");
    q.member = Some(fx.me.clone());
    let mine = fx.groups.list(&q, None, 10).await.unwrap();
    assert_eq!(mine.items.len(), 1);
    assert_eq!(
        mine.items[0].direct_members,
        Some(1),
        "the owner is the one member"
    );
    q.member = Some(fs_group_directory::person(9));
    assert_eq!(fx.groups.list(&q, None, 10).await.unwrap().items.len(), 0);
    q.member = None;
    q.parent = ParentFilter::ChildrenOf(fs_group_directory::object_id(3));
    assert!(matches!(
        fx.groups.list(&q, None, 10).await,
        Err(Error::NotFound(_))
    ));
    q.parent = ParentFilter::ChildrenOf(g.id);
    assert_eq!(fx.groups.list(&q, None, 10).await.unwrap().items.len(), 0);
}
