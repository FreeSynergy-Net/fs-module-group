//! Shared by the tests: a core over a real `LocalGroups` in memory (the people book is a `FakePeople`), a context per person,
//! one `page`, one `apply`.
//!
//! Pattern: Test fixture – one core over a real in-memory store with a fake people book, and the helpers to ask it as a person.
#![allow(dead_code)]
#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use std::sync::Arc;

use fs_group::{Clock, LocalGroups};
use fs_group_service::GroupCore;
use fs_kernel_group_directory::FakePeople;
use fs_kernel_group_directory::groups::shared::PersonRef;
use fs_kernel_group_directory::groups::{GroupDraft, GroupRecords, NestingMode, Visibility};
use fs_kernel_interfaces::decision::{Decide, Ruling};
use fs_kernel_interfaces::module::{
    Actor, Allowed, Applied, Ask, Caller, Context, Denied, HiddenReason, ModuleCore, ModuleRead,
    Page, PageQuery, Refusal, RevisionToken, RightsRules, Value, Verdict,
};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName};
use fs_kernel_types::Utc;

/// The command `key` on the kind Group, as the wrapper would build it.
pub fn group_command(activity: &str, key: &str) -> Command {
    Command::new(
        KindName::parse("Group").unwrap(),
        activity,
        &CommandKey::parse(key).unwrap(),
    )
}

/// Rights that allow everybody: the provider's own rights then decide (what the per-request actor is for).
pub struct AllowAll;

impl Decide<Ask<'_>> for AllowAll {
    type Yes = Allowed;
    type No = Denied;

    fn decide(&self, _ask: &Ask<'_>) -> Verdict {
        Ruling::Yes(Allowed::new())
    }
}

impl RightsRules for AllowAll {
    fn hidden(&self, _who: &Context, _record: &str, _field: &str) -> Option<HiddenReason> {
        None
    }
}

pub struct Fx {
    pub people: Arc<FakePeople>,
    pub groups: Arc<LocalGroups>,
    pub core: GroupCore<LocalGroups>,
    pub me: PersonRef,
}

impl Fx {
    pub async fn new() -> Self {
        let people = Arc::new(FakePeople::new());
        let me = people.human("Mia Owner");
        let groups = Arc::new(
            LocalGroups::open(
                ":memory:",
                me.clone(),
                Clock::system(),
                people.clone(),
                people.clone(),
            )
            .await
            .unwrap()
            .with_people(people.clone()),
        );
        let core = GroupCore::local(groups.clone(), people.clone(), Box::new(AllowAll));
        Self {
            people,
            groups,
            core,
            me,
        }
    }

    /// A group made by `me` (she becomes its owner).
    pub async fn make(
        &self,
        name: &str,
        visibility: Visibility,
    ) -> fs_kernel_group_directory::groups::Group {
        let draft = GroupDraft {
            name: name.to_owned(),
            kind: Some("Team".to_owned()),
            description: None,
            default_mode: NestingMode::BottomUp,
            visibility,
            sensitive: false,
            mirror: false,
        };
        self.groups.create(draft).await.unwrap()
    }
}

pub fn ctx(who: &PersonRef) -> Context {
    Context::from_connection(
        Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        },
        Actor::Person,
        who.clone(),
    )
}

pub async fn page<G>(
    core: &GroupCore<G>,
    who: &PersonRef,
    form: &str,
    scope: &str,
) -> Result<Page, Refusal>
where
    G: fs_group_service::GroupContract,
{
    let mut q = PageQuery::default();
    q.form = form.into();
    q.scope = scope.into();
    core.page(&ctx(who), q).await
}

pub async fn invoke<G>(
    core: &GroupCore<G>,
    who: &PersonRef,
    command: &str,
    record: &str,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal>
where
    G: fs_group_service::GroupContract,
{
    // What the wrapper would hand the core; the kind and activity play no part below the door.
    let mut sent = group_command("Update", command);
    sent.what.record = (!record.is_empty()).then(|| record.to_owned());
    sent.what.args = args.iter().map(|(k, v)| Value::new(k, v)).collect();
    core.apply(&sent.stamped_by_connection(ctx(who), Utc::from_millis(0)))
        .await
}

/// `invoke` with the `expect` of the call: the revision the caller saw (`None` = none sent).
pub async fn invoke_expect<G>(
    core: &GroupCore<G>,
    who: &PersonRef,
    command: &str,
    args: &[(&str, &str)],
    expect: Option<&str>,
) -> Result<Applied, Refusal>
where
    G: fs_group_service::GroupContract,
{
    let mut sent = group_command("Update", command);
    sent.what.args = args.iter().map(|(k, v)| Value::new(k, v)).collect();
    sent.what.expect = expect.and_then(RevisionToken::from_wire_text);
    core.apply(&sent.stamped_by_connection(ctx(who), Utc::from_millis(0)))
        .await
}

/// The rows of `scope` of the form `rows@1.0.0`, asked as `who`.
pub async fn rows_of<G>(
    core: &GroupCore<G>,
    who: &PersonRef,
    scope: &str,
) -> Result<Vec<fs_kernel_interfaces::module::RecordView>, Refusal>
where
    G: fs_group_service::GroupContract,
{
    page(core, who, "rows@1.0.0", scope)
        .await
        .map(|p| p.records)
}

/// A group of `owner`'s own making (she becomes its owner), visible to everyone.
pub async fn made_by(
    fx: &Fx,
    owner: &PersonRef,
    name: &str,
) -> fs_kernel_group_directory::groups::Group {
    let draft = GroupDraft {
        name: name.to_owned(),
        kind: Some("Team".to_owned()),
        description: None,
        default_mode: NestingMode::BottomUp,
        visibility: Visibility::Everyone,
        sensitive: false,
        mirror: false,
    };
    fx.groups
        .as_actor(owner.clone())
        .create(draft)
        .await
        .unwrap()
}

pub fn text<'a>(r: &'a fs_kernel_interfaces::module::RecordView, path: &str) -> Option<&'a str> {
    r.values
        .iter()
        .find(|v| v.path == path)
        .map(|v| v.text.as_str())
}

/// The reference of a person as the text a command takes.
pub fn who(p: &PersonRef) -> String {
    use fs_kernel_group_directory::groups::shared::BasicValue as _;
    p.id.canonical()
}

/// The address `FakePeople::human` gives a person: an invitation names her by it, so the directory answers with her own reference
/// (the reference of a bare profile is a `Profile`, which the invited account cannot answer as).
pub fn mail(name: &str) -> String {
    format!(
        "mailto:{}@example.org",
        name.to_lowercase().replace(' ', ".")
    )
}
