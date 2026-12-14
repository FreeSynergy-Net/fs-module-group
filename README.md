# FreeSynergy module group

FreeSynergy module `group`: the one source of truth for groups of people and who belongs to them (since when, with which role).
Crate `fs-group` holds `LocalGroups`, the provider of the `groups` contract (crate `fs-kernel-group-directory` of fs-kernel-interfaces) over
typed fs-objects v5 tables `group_group` and `group_membership`. Inside, a group is an ActivityStreams 2 `Group` and a membership
a `Relationship` in the form of W3C `org:Membership`.

**Status: 0.4.0, stage 1.** What works: groups (create, rename, change, trash, restore; a group has a kind, a
description, a visibility and a mode) and their members (add a person or a profile as `member` or `manager`, change the role, leave;
a former member stays listed as such), read and written over the service `fs-group-service` with 11 commands and the forms `rows` and
`single-record`; the display name of a member is read from the module person and never stored. The provider `LocalGroups` passes the
conformance rules of `GroupRecords` and `GroupMemberships`. What does NOT work yet: nesting of groups (a group in a group), invitations,
rights beyond the levels of the own memberships (no grants), the rules for AI helpers (they need facts of the module person), the
Kanidm link, a dialog that picks a person (the parameter is plain text for now). The end-to-end run over the socket against the real
person service is `tests/end_to_end.rs`; a release has not been built from this repository yet.

**Installed setup, names and the human mark:** where each module runs as its own process, the group module asks the socket of the module person with a narrow client (`people.names.get`: display name and the human/AI mark, nothing else; `person.facts` is not asked). Be aware: any local program of this OS user may look up person references, display names and the human/AI mark of the module person, read only. The group stores only the person reference, never a name. Only a clear "human" answer adds a member; an open or missing mark refuses with "mark this contact as a person first".

**What does NOT belong here:** persons and contact data (module person), the postal address of an organisation (a person profile of
kind `org`), contracts and pay (a later module), accounts and login (Kanidm, fs-access), the fields of a member's role (their
owner), resources.

## Crates

- `fs-group`: `LocalGroups` (domain `group_`, store adapter, error mapping, AS2 constants, the records and the memberships).
- `fs-group-service`: the program `fs-group-service` (socket `group.sock`; `--sample` serves fixed sample data, read only).

## About the AI help

This repository is written with the help of Claude (Anthropic), an AI (Claude Sonnet 5.5). The commits say so (`Co-Authored-By`).
Every change is checked by tests and by a second review before it lands on `main`.

Licence: MIT OR Apache-2.0.
