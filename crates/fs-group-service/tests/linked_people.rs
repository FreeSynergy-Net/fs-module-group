//! The module as a linked program gets it (through its maker): it has no way to the people, says so, and offers nothing it
//! cannot do.
//!
//! Pattern: Scenario test over the Abstract Factory `fs_rpc::Maker`, spoken to over the capability of one connection.

use fs_group_directory::FakePeople;
use fs_group_service::maker;
use fs_interfaces::common_capnp::cursor;
use fs_interfaces::formsource_capnp::form_source;
use fs_interfaces::module::Actor;
use fs_rpc::{Caller, Start};
use tokio::task::LocalSet;

/// One row: the commands it offers and its values.
type Row = (Vec<String>, Vec<(String, String)>);

fn text(t: capnp::Result<capnp::text::Reader<'_>>) -> String {
    t.unwrap().to_string().unwrap()
}

/// One `invoke`: the problem type and status (empty and 0 when it went through) and the record of the answer.
async fn invoke(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pair: (&str, &str),
) -> (String, u16, String) {
    let mut request = source.invoke_request();
    {
        let mut p = request.get();
        p.set_command(command);
        p.set_record(record);
        let mut args = p.init_args(1);
        let mut a = args.reborrow().get(0);
        a.set_path(pair.0);
        a.set_text(pair.1);
    }
    let answer = request.send().promise.await.unwrap();
    let answer = answer.get().unwrap();
    let problem = answer.get_problem().unwrap();
    let record = text(answer.get_result().unwrap().get_record());
    (text(problem.get_type()), problem.get_status(), record)
}

async fn rows(source: &form_source::Client, scope: &str) -> Vec<Row> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form("rows@1.0.0");
        p.set_scope(scope);
        p.set_limit(100);
        let _: cursor::Builder<'_> = p.init_cursor();
    }
    let answer = request.send().promise.await.unwrap();
    let page = answer.get().unwrap().get_page().unwrap();
    let records = page.get_records().unwrap();
    records
        .iter()
        .map(|r| {
            let may = r.get_may().unwrap().iter().map(text).collect();
            let values = r.get_values().unwrap().iter();
            let values = values
                .map(|v| (text(v.get_path()), text(v.get_text())))
                .collect();
            (may, values)
        })
        .collect()
}

#[tokio::test(flavor = "current_thread")]
async fn a_linked_group_adds_nobody_and_does_not_offer_it() {
    let dir = tempfile::tempdir().unwrap();
    let me = FakePeople::new().human("Mia Owner");
    LocalSet::new()
        .run_until(async {
            let start =
                Start::new(dir.path().join("data"), |_: &Caller| Actor::Person).with_owner(me);
            let mut made = maker().make(start).await.unwrap();
            let client = made.bootstrap(&Caller::new("1000", None));
            let source = form_source::Client { client };
            let (kind, _, group) = invoke(&source, "group.create", "", ("name", "Own")).await;
            assert_eq!(kind, "");

            let offered = rows(&source, "groups").await.remove(0).0;
            assert_eq!(offered, ["group.update", "group.delete"]);

            let members = format!("members?group={group}");
            let before = rows(&source, &members).await;
            let (kind, status, _) =
                invoke(&source, "group.member.add", &group, ("person", "me")).await;
            // A linked program has no facts port either, so its owner is not a known human: the add is refused as forbidden (the
            // direct writes need a human asker, K4) before the people port is asked. Fail closed; nothing is written.
            assert_eq!((kind.as_str(), status), ("form-source-forbidden", 403));
            assert_eq!(rows(&source, &members).await, before, "nothing is written");

            assert_eq!(before.len(), 1);
            let name = before[0].1.iter().find(|(path, _)| path == "person");
            assert_eq!(name.map(|(_, shown)| shown.as_str()), Some(""));
        })
        .await;
}
