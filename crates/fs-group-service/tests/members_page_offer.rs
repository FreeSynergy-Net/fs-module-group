//! What the PAGE of the members of one group offers: adding a member, and only while the module has a way to the people.
//!
//! Pattern: Scenario test (given a group, when its members page is read, then the page offers exactly what may come next).

mod common;

use common::{Fx, page};
use fs_kernel_group_directory::groups::Visibility;
use fs_kernel_group_directory::groups::shared::BasicValue as _;
use fs_group_service::{GroupCore, SCOPE_GROUPS};

const ROWS: &str = "rows@1.0.0";

fn members_of(id: &str) -> String {
    format!(
        "members?group={}",
        form_urlencoded::byte_serialize(id.as_bytes()).collect::<String>()
    )
}

#[tokio::test]
async fn the_members_page_of_a_group_offers_adding_a_member() {
    let fx = Fx::new().await;
    let group = fx.make("Garden club", Visibility::Everyone).await;
    let scope = members_of(&group.id.canonical());
    let current = page(&fx.core, &fx.me, ROWS, &scope).await.unwrap();
    assert_eq!(current.may, ["group.member.add"]);
    let former = page(&fx.core, &fx.me, ROWS, &format!("{scope}&filter=former"))
        .await
        .unwrap();
    assert_eq!(
        former.may,
        Vec::<String>::new(),
        "former members: nothing to add to"
    );
}

#[tokio::test]
async fn the_sample_data_offers_nothing_on_its_members_page() {
    let sample = fs_kernel_group_directory::sample();
    let me = sample.groups.asker();
    let names: std::sync::Arc<dyn fs_kernel_group_directory::groups::PersonDirectory> =
        sample.people.clone();
    let core = GroupCore::sample(
        std::sync::Arc::new(sample.groups),
        names,
        Box::new(common::AllowAll),
    );
    let groups = page(&core, &me, ROWS, SCOPE_GROUPS).await.unwrap();
    let id = groups.records[0].id.clone();
    let members = page(&core, &me, ROWS, &members_of(&id)).await.unwrap();
    assert_eq!(members.may, Vec::<String>::new());
}
