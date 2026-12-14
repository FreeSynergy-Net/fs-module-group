//! Cases of `GroupMemberships` that the contract's conformance does not check (some come from the old fs-groups-core
//! tests, written anew): profiles as members (decision U1), the wrong arts, the owner role, the people port, the
//! `LastManager` protection, former members in no rule, the numbers and pages, the hidden members of a trashed group.
//!
//! Pattern: Scenario tests (given a store, when members are added, changed and removed, then the rules the conformance does not look at hold).

// Short names for the group, person, membership and connection of a case read better than long ones.
#![allow(clippy::many_single_char_names)]

mod common;

use common::{Fx, draft};
use fs_kernel_group_directory::groups::shared::PersonArt;
use fs_kernel_group_directory::groups::{
    Error, Field, GroupMemberships, GroupRecords, MemberFilter, ProblemKind, Right, role_manager,
    role_owner,
};
use fs_kernel_group_directory::{group_ref, person};

#[tokio::test]
async fn a_profile_is_a_member_and_a_group_or_organisation_is_not() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let mut profile = fx.people.human("Pia Profile");
    profile.art = PersonArt::Profile;
    fx.people
        .insert(profile.clone(), "Pia Profile", Some(false));
    let m = fx.groups.add_member(g.id, &profile, None).await.unwrap();
    assert_eq!(m.person.art, PersonArt::Profile);
    // Profile and person with the same IRI are two different members.
    let mut as_person = profile.clone();
    as_person.art = PersonArt::Person;
    fx.people.insert(as_person.clone(), "Pia", Some(false));
    assert!(fx.groups.add_member(g.id, &as_person, None).await.is_ok());
    for art in [PersonArt::Group, PersonArt::Organization] {
        let mut x = profile.clone();
        x.art = art;
        let e = fx.groups.add_member(g.id, &x, None).await.err();
        assert!(
            matches!(e, Some(Error::WrongArt { field: Field::Person, got }) if got == art),
            "{e:?}"
        );
    }
    let e = fx
        .groups
        .add_member(g.id, &group_ref(g.id), None)
        .await
        .err();
    assert!(matches!(e, Some(Error::WrongArt { .. })), "{e:?}");
}

#[tokio::test]
async fn a_frozen_copy_is_refused() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let mut p = fx.people.human("Pia");
    p.abzug = Some(g.id);
    let e = fx.groups.add_member(g.id, &p, None).await.err();
    assert!(
        matches!(&e, Some(Error::Invalid(v)) if v[0].problem == ProblemKind::NoAbzug),
        "{e:?}"
    );
}

#[tokio::test]
async fn the_owner_role_is_never_given_over_a_member_path() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia");
    let e = fx
        .groups
        .add_member(g.id, &p, Some(&role_owner()))
        .await
        .err();
    assert!(
        matches!(
            e,
            Some(Error::Forbidden {
                right: Right::Manage,
                ..
            })
        ),
        "{e:?}"
    );
    let m = fx.groups.add_member(g.id, &p, None).await.unwrap();
    let e = fx
        .groups
        .set_role(m.id, m.revision, Some(&role_owner()))
        .await
        .err();
    assert!(
        matches!(
            e,
            Some(Error::Forbidden {
                right: Right::Manage,
                ..
            })
        ),
        "{e:?}"
    );
    let other = fs_group::roles::role_member();
    assert!(
        fx.groups
            .set_role(m.id, m.revision, Some(&other))
            .await
            .is_ok()
    );
    let unknown = fs_kernel_group_directory::groups::RoleRef(person(7).id);
    let e = fx.groups.add_member(g.id, &p, Some(&unknown)).await.err();
    assert!(
        matches!(&e, Some(Error::Invalid(v)) if v[0].field == Field::Role),
        "{e:?}"
    );
}

#[tokio::test]
async fn without_a_people_port_nobody_is_added() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let bare = fs_group::LocalGroups::open(
        ":memory:",
        fx.me.clone(),
        fs_group::Clock::from_counter(fx.now.clone()),
        fx.people.clone(),
        fx.people.clone(),
    )
    .await
    .unwrap();
    let g2 = bare.create(draft("Chor")).await.unwrap();
    let p = fx.people.human("Pia");
    let e = bare.add_member(g2.id, &p, None).await.err();
    assert!(matches!(e, Some(Error::Unavailable(_))), "{e:?}");
    let _ = g;
}

#[tokio::test]
async fn the_last_owner_cannot_leave_and_the_last_manager_cannot_step_down() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let mine = fx
        .groups
        .members(g.id, MemberFilter::Current, None, 5)
        .await
        .unwrap()
        .items;
    let owner = &mine[0];
    let e = fx
        .groups
        .remove_member(owner.id, owner.revision)
        .await
        .err();
    assert!(matches!(e, Some(Error::LastManager)), "{e:?}");
    let e = fx
        .groups
        .set_role(owner.id, owner.revision, None)
        .await
        .err();
    assert!(matches!(e, Some(Error::LastManager)), "{e:?}");
    // A manager can be removed or demoted while the owner stays.
    let p = fx.people.human("Pia");
    let m = fx
        .groups
        .add_member(g.id, &p, Some(&role_manager()))
        .await
        .unwrap();
    let m = fx.groups.set_role(m.id, m.revision, None).await.unwrap();
    assert!(fx.groups.remove_member(m.id, m.revision).await.is_ok());
}

#[tokio::test]
async fn a_plain_member_has_no_rights_a_manager_has() {
    let fx = Fx::new().await;
    let g = fx.groups.create(draft("Chor")).await.unwrap();
    let (a, b, c) = (
        fx.people.human("A"),
        fx.people.human("B"),
        fx.people.human("C"),
    );
    let ma = fx.groups.add_member(g.id, &a, None).await.unwrap();
    let mb = fx
        .groups
        .add_member(g.id, &b, Some(&role_manager()))
        .await
        .unwrap();
    fx.groups.act_as(a.clone());
    let e = fx.groups.add_member(g.id, &c, None).await.err();
    assert!(
        matches!(
            e,
            Some(Error::Forbidden {
                right: Right::AddMembers,
                ..
            })
        ),
        "{e:?}"
    );
    let e = fx.groups.set_role(mb.id, mb.revision, None).await.err();
    assert!(
        matches!(
            e,
            Some(Error::Forbidden {
                right: Right::Manage,
                ..
            })
        ),
        "{e:?}"
    );
    let e = fx.groups.remove_member(mb.id, mb.revision).await.err();
    assert!(
        matches!(
            e,
            Some(Error::Forbidden {
                right: Right::RemoveMembers,
                ..
            })
        ),
        "{e:?}"
    );
    fx.groups.act_as(b.clone());
    assert!(fx.groups.add_member(g.id, &c, None).await.is_ok());
    fx.groups.act_as(a.clone());
    assert!(
        fx.groups.remove_member(ma.id, ma.revision).await.is_ok(),
        "a person leaves on her own"
    );
    assert_eq!(fx.groups.groups_of(&a).await.unwrap().len(), 0);
}
