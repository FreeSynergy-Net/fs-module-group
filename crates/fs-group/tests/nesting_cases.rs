//! Cases of the module's own wiring of nesting (it asks the rule crate and writes what it says): flows per mode, cycles,
//! sensitive flow, mode changes, removal, the effect numbers, the walk and the depth limit as data.
//!
//! Pattern: Test fixture cases (one provider, one handle per asking person via `as_actor`). The contract's own rules stay the
//! judge of conformance; these cases fill a gap only.
//!
//! TODO delete this file when the rules nesting/directions/leaving run (N-2b, GroupRights): the
//! contract's rules then cover these cases (the wiring cases live in `nesting_wiring.rs`).

#![allow(clippy::many_single_char_names)]

mod common;

use common::{Fx, draft, made};
use fs_group::LocalGroups;
use fs_group_directory::groups::shared::{ObjectId, PersonRef};
use fs_group_directory::groups::{
    ConflictKind, Error, GroupMemberships, GroupNestings, GroupPatch, GroupRecords, NestOutcome,
    NestingMode, NestingSide,
};

async fn effective(g: &LocalGroups, group: ObjectId) -> Vec<PersonRef> {
    g.effective_members(group, None, 100)
        .await
        .unwrap()
        .items
        .into_iter()
        .map(|m| m.person)
        .collect()
}

async fn linked(
    g: &LocalGroups,
    c: ObjectId,
    p: ObjectId,
    m: NestingMode,
) -> fs_group_directory::groups::Nesting {
    match g.request_nesting(c, p, m).await.unwrap() {
        NestOutcome::Linked(e) => e,
        NestOutcome::Requested(_) => panic!("a request, not an edge"),
    }
}

#[tokio::test]
async fn members_flow_by_mode_with_their_origin() {
    let fx = Fx::new().await;
    let (low, up, chiefs, deputies, a, b) = (
        made(&fx, "low").await,
        made(&fx, "up").await,
        made(&fx, "chiefs").await,
        made(&fx, "deputies").await,
        made(&fx, "a").await,
        made(&fx, "b").await,
    );
    let (x, c, s) = (
        fx.people.human("X"),
        fx.people.human("C"),
        fx.people.human("S"),
    );
    for (g, p) in [(low, &x), (chiefs, &c), (b, &s)] {
        fx.groups.add_member(g, p, None).await.unwrap();
    }
    linked(&fx.groups, low, up, NestingMode::BottomUp).await;
    linked(&fx.groups, deputies, chiefs, NestingMode::TopDown).await;
    linked(&fx.groups, b, a, NestingMode::Single).await;
    let eff = fx
        .groups
        .effective_members(up, None, 10)
        .await
        .unwrap()
        .items;
    let got = eff.iter().find(|m| m.person == x).unwrap();
    assert!(got.direct.is_none());
    assert_eq!(got.inherited[0].from, Some(low));
    assert_eq!(got.inherited[0].via, vec![low, up]);
    assert!(effective(&fx.groups, low).await.contains(&x));
    assert!(
        effective(&fx.groups, deputies).await.contains(&c),
        "TopDown: chiefs are deputies too"
    );
    let dep = fx.people.human("D");
    fx.groups.add_member(deputies, &dep, None).await.unwrap();
    assert!(
        !effective(&fx.groups, chiefs).await.contains(&dep),
        "TopDown: nothing counts upwards"
    );
    assert!(
        !effective(&fx.groups, a).await.contains(&s),
        "Single: nothing flows"
    );
    let mine = fx.groups.groups_of(&x).await.unwrap();
    assert!(
        mine.iter()
            .any(|g| g.group == up && g.direct.is_none() && !g.inherited.is_empty())
    );
}

#[tokio::test]
async fn cycles_pairs_depth_and_sensitive() {
    let fx = Fx::new().await;
    let (a, b, c) = (
        made(&fx, "a").await,
        made(&fx, "b").await,
        made(&fx, "c").await,
    );
    for m in [
        NestingMode::BottomUp,
        NestingMode::TopDown,
        NestingMode::Single,
    ] {
        assert!(
            matches!(fx.groups.request_nesting(a, a, m).await, Err(Error::Cycle { path }) if path == vec![a, a])
        );
    }
    let ab = linked(&fx.groups, a, b, NestingMode::BottomUp).await;
    for m in [NestingMode::BottomUp, NestingMode::TopDown] {
        assert!(
            matches!(fx.groups.request_nesting(a, b, m).await, Err(Error::AlreadyThere(id)) if id == ab.id)
        );
    }
    assert!(matches!(
        fx.groups.request_nesting(b, a, NestingMode::BottomUp).await,
        Err(Error::Cycle { .. })
    ));
    linked(&fx.groups, b, c, NestingMode::BottomUp).await;
    assert!(
        matches!(fx.groups.request_nesting(a, c, NestingMode::TopDown).await, Err(Error::Cycle { path }) if path.first() == path.last())
    );
    // sensitive: no arc either way, Single stays, and a group in an arc cannot turn sensitive
    let s = fx
        .groups
        .create({
            let mut d = draft("sens");
            d.sensitive = true;
            d
        })
        .await
        .unwrap()
        .id;
    let p = made(&fx, "plain").await;
    for (ch, pa) in [(s, p), (p, s)] {
        assert!(matches!(
            fx.groups
                .request_nesting(ch, pa, NestingMode::BottomUp)
                .await,
            Err(Error::ModeConflict(ConflictKind::SensitiveFlow { .. }))
        ));
    }
    assert!(matches!(
        fx.groups.request_nesting(s, p, NestingMode::Single).await,
        Ok(NestOutcome::Linked(_))
    ));
    let rev = fx.groups.get(a).await.unwrap().unwrap().revision;
    let patch = GroupPatch {
        sensitive: Some(true),
        ..GroupPatch::default()
    };
    assert!(matches!(
        fx.groups.update(a, rev, patch).await,
        Err(Error::ModeConflict(_))
    ));
}

#[tokio::test]
async fn the_depth_limit_is_data_the_provider_is_given() {
    let fx = Fx::new().await;
    let groups = fx.groups.as_actor(fx.me.clone()).with_depth_limit(2);
    let ids: Vec<ObjectId> = {
        let mut v = Vec::new();
        for i in 0..4 {
            v.push(groups.create(draft(&format!("d{i}"))).await.unwrap().id);
        }
        v
    };
    linked(&groups, ids[0], ids[1], NestingMode::BottomUp).await;
    linked(&groups, ids[1], ids[2], NestingMode::BottomUp).await;
    assert!(matches!(
        groups
            .request_nesting(ids[2], ids[3], NestingMode::BottomUp)
            .await,
        Err(Error::TooDeep { max: 2 })
    ));
}

#[tokio::test]
async fn mode_changes_removal_effect_and_walk() {
    let fx = Fx::new().await;
    let (a, b, c, d) = (
        made(&fx, "a").await,
        made(&fx, "b").await,
        made(&fx, "c").await,
        made(&fx, "d").await,
    );
    let x = fx.people.human("X");
    fx.groups.add_member(a, &x, None).await.unwrap();
    let e = linked(&fx.groups, a, b, NestingMode::BottomUp).await;
    assert!(effective(&fx.groups, b).await.contains(&x));
    assert!(
        matches!(fx.groups.change_nesting_mode(e.id, e.revision, NestingMode::BottomUp).await, Err(Error::AlreadyThere(id)) if id == e.id)
    );
    assert!(matches!(
        fx.groups
            .change_nesting_mode(
                e.id,
                fs_group_directory::groups::shared::Revision(e.revision.0 + 9),
                NestingMode::Single
            )
            .await,
        Err(Error::Changed { .. })
    ));
    let Ok(NestOutcome::Linked(weak)) = fx
        .groups
        .change_nesting_mode(e.id, e.revision, NestingMode::Single)
        .await
    else {
        panic!("weaken")
    };
    assert!(weak.revision > e.revision && !effective(&fx.groups, b).await.contains(&x));
    let fx_numbers = fx
        .groups
        .nesting_effect(a, b, NestingMode::BottomUp)
        .await
        .unwrap();
    assert_eq!(
        (
            fx_numbers.groups_affected,
            fx_numbers.persons_gained,
            fx_numbers.persons_lost
        ),
        (1, 1, 0)
    );
    assert!(fx.groups.remove_nesting(e.id, e.revision).await.is_err());
    fx.groups.remove_nesting(e.id, weak.revision).await.unwrap();
    let left = fx.groups.nestings(a, NestingSide::AsChild).await.unwrap();
    assert_eq!(left, Vec::new());
    linked(&fx.groups, a, b, NestingMode::Single).await;
    linked(&fx.groups, a, c, NestingMode::BottomUp).await;
    linked(&fx.groups, b, d, NestingMode::TopDown).await;
    linked(&fx.groups, c, d, NestingMode::BottomUp).await;
    let up = fx.groups.ancestors(a).await.unwrap();
    assert!(up.len() == 3 && up.contains(&d));
    assert_eq!(fx.groups.descendants(d).await.unwrap().len(), 3);
    assert_eq!(
        effective(&fx.groups, d)
            .await
            .iter()
            .filter(|p| **p == x)
            .count(),
        1
    );
}
