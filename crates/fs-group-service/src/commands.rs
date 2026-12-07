//! The write commands on a group: `group.create`, `group.update`, `group.delete`, `group.restore`.
//!
//! Pattern: Command (one handler object per command, `handler.rs`) over the trait `GroupRecords` – the text values of the wire as
//! the draft or patch of the contract, a failure of the contract as a `Refusal`. The actor is the person of the context (the
//! provider of the request is asked as her, `core.rs`), never an argument; the right to write is the contract's (`Forbidden`),
//! asked once more by `Guarded`. An `expect` is refused (no compare-and-set yet), the sample data is read only.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_group_directory::groups::shared::{ObjectId, Revision};
use fs_group_directory::groups::{GroupMemberships, GroupRecords};
use fs_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::Keyed;

use crate::args::{collect, record_id};
use crate::errors::{no_expect, refusal_of};
use crate::forms::{COMMAND_CREATE, COMMAND_DELETE, COMMAND_RESTORE, COMMAND_UPDATE, refuse};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::write_args::{
    CREATE_ARGS, DELETE_ARGS, Fields, RESTORE_ARGS, UPDATE_ARGS, group_needed,
};

/// The answer of a command that made or changed a record: its id and a word.
pub(crate) fn done(id: ObjectId, word: &str) -> Applied {
    let mut done = Applied::default();
    done.record = record_id(id);
    word.clone_into(&mut done.text);
    done
}

/// `group.create`: a new group; the person of the request becomes its owner. Works on an empty store.
pub(crate) struct Create;

impl Keyed for Create {
    fn key(&self) -> &str {
        COMMAND_CREATE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Create {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &CREATE_ARGS)?;
            if c.record.as_deref().is_some_and(|r| !r.is_empty()) {
                return Err(refuse(
                    "bad-arguments",
                    400,
                    format!("{COMMAND_CREATE} is about the set: `record` must be empty"),
                ));
            }
            no_expect(c)?;
            unit.writable()?;
            let draft = Fields::of(&got)?.draft()?;
            let made = unit
                .provider
                .create(draft)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "group-created"))
        })
    }
}

/// `group.update`: rename and change the fields that are given; the group is named by id or by name.
pub(crate) struct Update;

impl Keyed for Update {
    fn key(&self) -> &str {
        COMMAND_UPDATE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Update {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &UPDATE_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let patch = Fields::of(&got)?.patch()?;
            let provider = &*unit.provider;
            let id =
                group_needed(provider, c.record.as_deref(), got.get("id"), "id", false).await?;
            let old = living(provider, id).await?;
            let made = provider
                .update(id, old, patch)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "group-updated"))
        })
    }
}

/// `group.delete`: the group goes to the trash (the answer says until when it can be restored).
pub(crate) struct Delete;

impl Keyed for Delete {
    fn key(&self) -> &str {
        COMMAND_DELETE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Delete {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &DELETE_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let provider = &*unit.provider;
            let id =
                group_needed(provider, c.record.as_deref(), got.get("id"), "id", false).await?;
            let old = living(provider, id).await?;
            provider.delete(id, old).await.map_err(|e| refusal_of(&e))?;
            Ok(done(id, "group-deleted"))
        })
    }
}

/// `group.restore`: a group of the trash is back.
pub(crate) struct Restore;

impl Keyed for Restore {
    fn key(&self) -> &str {
        COMMAND_RESTORE
    }
}

impl<G: GroupRecords + GroupMemberships + 'static> GroupCommand<G> for Restore {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &RESTORE_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let provider = &*unit.provider;
            let id = group_needed(provider, c.record.as_deref(), got.get("id"), "id", true).await?;
            let back = provider.restore(id).await.map_err(|e| refusal_of(&e))?;
            Ok(done(back.id, "group-restored"))
        })
    }
}

/// The revision of the living group `id`; none (or one in the trash) is `unknown-record`.
async fn living<G: GroupRecords>(provider: &G, id: ObjectId) -> Result<Revision, Refusal> {
    provider
        .get(id)
        .await
        .map_err(|e| refusal_of(&e))?
        .map(|g| g.revision)
        .ok_or_else(|| refuse("unknown-record", 404, "no such group"))
}
