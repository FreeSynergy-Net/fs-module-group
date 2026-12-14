//! The module as a linked program gets it (through its maker): it has no way to the people, says so, and offers nothing it
//! cannot do.
//!
//! Pattern: Scenario test over the Abstract Factory `fs_rpc::Maker`, spoken to over the capability of one connection.

use fs_group_service::maker;
use fs_kernel_group_directory::FakePeople;
use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_interfaces::module::Actor;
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
async fn a_linked_program_without_facts_creates_no_group() {
    let dir = tempfile::tempdir().unwrap();
    let me = FakePeople::new().human("Mia Owner");
    LocalSet::new()
        .run_until(async {
            let start =
                Start::new(dir.path().join("data"), |_: &Caller| Actor::Person).with_owner(me);
            let mut made = maker().make(start).await.unwrap();
            let client = made.bootstrap(&Caller::new("1000", None));
            let source = form_source::Client { client };
            // A linked program has no facts port, so its owner is not a known human: since 0.3.2 `group.create` asks the same
            // human rule as every write (a creator becomes the owner-member of the new group). Fail closed: refused, nothing is written.
            let (kind, status, _) = invoke(&source, "group.create", "", ("name", "Own")).await;
            assert_eq!((kind.as_str(), status), ("form-source-forbidden", 403));
            assert_eq!(rows(&source, "groups").await.len(), 0, "nothing is written");
        })
        .await;
}
