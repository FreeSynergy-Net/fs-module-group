# FreeSynergy module group

FreeSynergy module `group`: the one source of truth for groups of people and who belongs to them (since when, with which role).
Crate `fs-group` holds `LocalGroups`, the provider of the `groups` contract (crate `fs-group-directory` of fs-interfaces) over
typed fs-objects v5 tables `group_group` and `group_membership`. Inside, a group is an ActivityStreams 2 `Group` and a membership
a `Relationship` in the form of W3C `org:Membership`.

**Status: 0.1.0, stage 1 (not tagged yet).** What works: groups (create, rename, change, trash, restore; a group has a kind, a
description, a visibility and a mode) and their members (add a person or a profile as `member` or `manager`, change the role, leave;
a former member stays listed as such), read and written over the service `fs-group-service` with 11 commands and the forms `rows` and
`single-record`; the display name of a member is read from the module person and never stored. The provider `LocalGroups` passes the
conformance rules of `GroupRecords` and `GroupMemberships`. What does NOT work yet: nesting of groups (a group in a group), invitations,
rights beyond the levels of the own memberships (no grants), the rules for AI helpers (they need facts of the module person), the
Kanidm link, a dialog that picks a person (the parameter is plain text for now). The end-to-end run over the socket against the real
person service is `tests/end_to_end.rs`; a release has not been built from this repository yet.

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

## Auf Deutsch

FreeSynergy-Modul `group`: die eine Quelle der Wahrheit für Gruppen von Menschen und wer ihnen angehört (seit wann, mit welcher Rolle).
Das Crate `fs-group` enthält `LocalGroups`, den Anbieter des Vertrags `groups` (Crate `fs-group-directory` aus fs-interfaces) über
typisierte fs-objects-v5-Tabellen `group_group` und `group_membership`. Innen ist eine Gruppe ein ActivityStreams-2-`Group`, eine
Mitgliedschaft eine `Relationship` in der Form von W3C `org:Membership`.

**Stand: 0.1.0, Stufe 1 (noch nicht getaggt).** Was geht: Gruppen (anlegen, umbenennen, ändern, in den Papierkorb, wiederherstellen; eine
Gruppe hat Art, Beschreibung, Sichtbarkeit und Modus) und ihre Mitglieder (eine Person oder ein Profil als `member` oder `manager`
aufnehmen, Rolle ändern, austreten; ein ehemaliges Mitglied bleibt als solches aufgelistet), lesend und schreibend über den Dienst
`fs-group-service` mit 11 Befehlen und den Formen `rows` und `single-record`; der Anzeigename eines Mitglieds wird aus dem Modul person
gelesen und nie gespeichert. Der Anbieter `LocalGroups` besteht die Konformitätsregeln von `GroupRecords` und `GroupMemberships`. Was
NOCH NICHT geht: Verschachtelung von Gruppen (Gruppe in Gruppe), Einladungen, Rechte über die Stufen der eigenen Mitgliedschaften hinaus
(keine Rechtevergabe über Grants), die Regeln für KI-Helfer (sie brauchen Fakten des Moduls person), die Anbindung an Kanidm, ein Dialog,
der eine Person auswählt (der Parameter ist vorerst einfacher Text). Der Ende-zu-Ende-Lauf über den Socket gegen den echten Person-Dienst
ist `tests/end_to_end.rs`; aus diesem Repository wurde noch kein Release gebaut.

**Was NICHT hierher gehört:** Personen und Kontaktdaten (Modul person), die Anschrift einer Organisation (Personenprofil der Art `org`),
Verträge und Gehalt (späteres Modul), Konten und Anmeldung (Kanidm, fs-access), die Felder der Rolle eines Mitglieds (deren Besitzer),
Ressourcen.

Mit Hilfe von Claude (KI, Anthropic; Claude Sonnet 5.5) gebaut. Die Commits nennen das (`Co-Authored-By`). Jede Änderung wird durch Tests
und eine zweite Prüfung geprüft, bevor sie auf `main` landet. Lizenz MIT OR Apache-2.0.
