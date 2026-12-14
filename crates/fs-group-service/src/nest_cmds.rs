//! The commands on the edges between groups: `nesting.request`, `nesting.effect`, `nesting.answer`, `nesting.withdraw`,
//! `nesting.mode`, `nesting.remove`.
//!
//! Pattern: Command (one handler object per command, `handler.rs`) over the trait `GroupNestings` – one command per method of the
//! contract, nothing bundled. The rights are the contract's (`Forbidden`, `NotFound` for a group the asker may not know of), asked
//! once more by `Guarded`; the actor is the person of the request. A write that names a row takes the revision the caller saw as the
//! `expect` of the call; the contract answers `Changed` where the row has moved on.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_group_directory::groups::{NestOutcome, NestingMode};
use fs_kernel_interfaces::module::{Applied, Context, Invocation, Refusal};
use fs_kernel_registry::Keyed;

use crate::args::{bad, collect};
use crate::commands::done;
use crate::contract::GroupContract;
use crate::errors::{no_expect, refusal_of};
use crate::forms::{
    COMMAND_NESTING_ANSWER, COMMAND_NESTING_EFFECT, COMMAND_NESTING_MODE, COMMAND_NESTING_REMOVE,
    COMMAND_NESTING_REQUEST, COMMAND_NESTING_WITHDRAW,
};
use crate::handler::{GroupCommand, Reply, Unit};
use crate::nest_args::{
    NESTING_ANSWER_ARGS, NESTING_EFFECT_ARGS, NESTING_MODE_ARGS, NESTING_REMOVE_ARGS,
    NESTING_REQUEST_ARGS, NESTING_WITHDRAW_ARGS, expected_of, request_answer_of, row_of,
};
use crate::nest_rows::mode_of;
use crate::write_args::group_needed;

/// The mode a `mode` argument names; none is the default of a new group: bottom-up.
fn mode_given(text: Option<&String>) -> Result<NestingMode, Refusal> {
    match text.map(|t| t.trim()).filter(|t| !t.is_empty()) {
        None => Ok(NestingMode::BottomUp),
        Some(t) => mode_of(t).ok_or_else(|| bad("mode", "is bottom_up, top_down or single")),
    }
}

/// The word an outcome of a request or a mode change says: the edge is there, or a request waits for the other side.
fn outcome(o: &NestOutcome) -> Applied {
    match o {
        NestOutcome::Linked(n) => done(n.id, "nesting-linked"),
        NestOutcome::Requested(r) => done(r.id, "nesting-requested"),
    }
}

/// `nesting.request`: the child group is nested under the parent group in a mode.
pub(crate) struct Request;

impl Keyed for Request {
    fn key(&self) -> &str {
        COMMAND_NESTING_REQUEST
    }
}

impl<G: GroupContract> GroupCommand<G> for Request {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_REQUEST_ARGS)?;
            no_expect(c)?;
            unit.writable()?;
            let p = &*unit.provider;
            let child = group_needed(p, None, got.get("child"), "child", false).await?;
            let parent = group_needed(p, None, got.get("parent"), "parent", false).await?;
            let mode = mode_given(got.get("mode"))?;
            let linked = p
                .request_nesting(child, parent, mode)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(outcome(&linked))
        })
    }
}

/// `nesting.effect`: what the edge would change, as numbers; nothing is written.
pub(crate) struct Effect;

impl Keyed for Effect {
    fn key(&self) -> &str {
        COMMAND_NESTING_EFFECT
    }
}

impl<G: GroupContract> GroupCommand<G> for Effect {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_EFFECT_ARGS)?;
            no_expect(c)?;
            let p = &*unit.provider;
            let child = group_needed(p, None, got.get("child"), "child", false).await?;
            let parent = group_needed(p, None, got.get("parent"), "parent", false).await?;
            let mode = mode_given(got.get("mode"))?;
            let e = p
                .nesting_effect(child, parent, mode)
                .await
                .map_err(|e| refusal_of(&e))?;
            let mut said = Applied::default();
            said.text = format!(
                "nesting-effect:{}:{}:{}",
                e.groups_affected, e.persons_gained, e.persons_lost
            );
            Ok(said)
        })
    }
}

/// `nesting.answer`: the asked side approves or declines a request (the revision of the request is the `expect`).
pub(crate) struct Answer;

impl Keyed for Answer {
    fn key(&self) -> &str {
        COMMAND_NESTING_ANSWER
    }
}

impl<G: GroupContract> GroupCommand<G> for Answer {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_ANSWER_ARGS)?;
            unit.writable()?;
            let (request, expected) = (row_of(c, &got, "request")?, expected_of(c)?);
            let answer = request_answer_of(&got)?;
            let made = unit
                .provider
                .answer_nesting_request(request, expected, answer)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "nesting-answered"))
        })
    }
}

/// `nesting.withdraw`: the asking side takes its request back.
pub(crate) struct Withdraw;

impl Keyed for Withdraw {
    fn key(&self) -> &str {
        COMMAND_NESTING_WITHDRAW
    }
}

impl<G: GroupContract> GroupCommand<G> for Withdraw {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_WITHDRAW_ARGS)?;
            unit.writable()?;
            let (request, expected) = (row_of(c, &got, "request")?, expected_of(c)?);
            let made = unit
                .provider
                .withdraw_nesting_request(request, expected)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(made.id, "nesting-withdrawn"))
        })
    }
}

/// `nesting.mode`: change the mode of an edge (weakening is at once, strengthening may need the other side).
pub(crate) struct Mode;

impl Keyed for Mode {
    fn key(&self) -> &str {
        COMMAND_NESTING_MODE
    }
}

impl<G: GroupContract> GroupCommand<G> for Mode {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_MODE_ARGS)?;
            unit.writable()?;
            let (nesting, expected) = (row_of(c, &got, "nesting")?, expected_of(c)?);
            let mode = mode_of(got.get("mode").map_or("", |m| m.trim()))
                .ok_or_else(|| bad("mode", "is bottom_up, top_down or single (needed)"))?;
            let changed = unit
                .provider
                .change_nesting_mode(nesting, expected, mode)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(outcome(&changed))
        })
    }
}

/// `nesting.remove`: the edge is dissolved ("leaving always works": one side's right is enough).
pub(crate) struct Remove;

impl Keyed for Remove {
    fn key(&self) -> &str {
        COMMAND_NESTING_REMOVE
    }
}

impl<G: GroupContract> GroupCommand<G> for Remove {
    fn run<'a>(&'a self, unit: &'a Unit<G>, _: &'a Context, c: &'a Invocation) -> Reply<'a> {
        Box::pin(async move {
            let got = collect(&c.args, &NESTING_REMOVE_ARGS)?;
            unit.writable()?;
            let (nesting, expected) = (row_of(c, &got, "nesting")?, expected_of(c)?);
            unit.provider
                .remove_nesting(nesting, expected)
                .await
                .map_err(|e| refusal_of(&e))?;
            Ok(done(nesting, "nesting-removed"))
        })
    }
}
