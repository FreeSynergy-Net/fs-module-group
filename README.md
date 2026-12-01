# FreeSynergy module group

FreeSynergy module `group`: the one source of truth for groups of people and who belongs to them (since when, with which role).
Crate `fs-group` will hold `LocalGroups`, the provider of the `groups` contract (crate `fs-group-directory` of fs-interfaces) over
typed fs-objects v5 tables `group_group` and `group_membership`. Inside, a group is an ActivityStreams 2 `Group` and a membership
a `Relationship` in the form of W3C `org:Membership`.

**Status: work in progress, nothing to use yet.** This is the frame (work package G1): the workspace, the CI callers, the domain with
its two tables, the store adapter and the AS2 constants. There is no provider and no service yet (next: `GroupRecords`, then
`GroupMemberships`, then the service `fs-group-service`). The contract `fs-group-directory` 0.4.2 is not in the registry
`freesynergy` yet, so this branch does not build without the dev file `.cargo/dev-patch.toml` (local path, never for `main`) and
the CI is red until the contract is published. Nothing is worked around.

**What does NOT belong here:** persons and contact data (module person), the postal address of an organisation (a person profile of
kind `org`), contracts and pay (a later module), accounts and login (Kanidm, fs-access), the fields of a member's role (their
owner), resources.

## Crates

- `fs-group`: the frame of `LocalGroups` (domain `group_`, store adapter, error mapping, AS2 constants).

## About the AI help

This repository is written with the help of Claude (Anthropic), an AI (Claude Sonnet 5.5). The commits say so (`Co-Authored-By`).
Every change is checked by tests and by a second review before it lands on `main`.

Licence: MIT OR Apache-2.0.

## Auf Deutsch

FreeSynergy-Modul `group`: die eine Quelle der Wahrheit für Gruppen von Menschen und wer ihnen angehört (seit wann, mit welcher Rolle).
Das Crate `fs-group` enthält künftig `LocalGroups`, den Anbieter des Vertrags `groups` (Crate `fs-group-directory` aus fs-interfaces) über
typisierte fs-objects-v5-Tabellen `group_group` und `group_membership`. Innen ist eine Gruppe ein ActivityStreams-2-`Group`, eine
Mitgliedschaft eine `Relationship` in der Form von W3C `org:Membership`.

**Stand: in Arbeit, noch nicht benutzbar.** Das ist das Gerüst (Arbeitspaket G1): Workspace, CI-Aufrufer, Domain mit zwei Tabellen,
Store-Adapter und AS2-Konstanten. Es gibt noch keinen Anbieter und keinen Dienst (als Nächstes: `GroupRecords`, dann `GroupMemberships`,
dann der Dienst `fs-group-service`). Der Vertrag `fs-group-directory` 0.4.2 steht noch nicht im Registry `freesynergy`; dieser Zweig baut
daher nur mit der Entwicklungsdatei `.cargo/dev-patch.toml` (lokaler Pfad, nie für `main`), und die CI ist rot, bis der Vertrag
veröffentlicht ist. Es wird nichts umgangen.

**Was NICHT hierher gehört:** Personen und Kontaktdaten (Modul person), die Anschrift einer Organisation (Personenprofil der Art `org`),
Verträge und Gehalt (späteres Modul), Konten und Anmeldung (Kanidm, fs-access), die Felder der Rolle eines Mitglieds (deren Besitzer),
Ressourcen.

Mit Hilfe von Claude (KI, Anthropic; Claude Sonnet 5.5) gebaut. Die Commits nennen das (`Co-Authored-By`). Jede Änderung wird durch Tests
und eine zweite Prüfung geprüft, bevor sie auf `main` landet. Lizenz MIT OR Apache-2.0.
