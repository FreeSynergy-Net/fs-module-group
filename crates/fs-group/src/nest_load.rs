//! The groups, edges and memberships of the store, loaded as the tree of the rule crate.
//!
//! Pattern: Builder (reads the rows in force into `Tree::from_parts`; the rule crate does all the thinking: cycles, depth,
//! sensitive flow, effective members). Nothing is decided here and no tree of our own is kept: a request loads, asks, writes.
//! Edges with a group in the trash are not loaded (they are not in force while the group is away). The depth limit is data the
//! caller hands in (the profile value), never a constant here.

use std::collections::BTreeMap;

use fs_kernel_group_directory::groups::shared::{BasicValue as _, ObjectId, PersonRef};
use fs_kernel_group_directory::groups::{Nesting, Result, Visibility};
use fs_lib_group_nesting::{DepthLimit, Edge, Group, Mode, Tree};

use crate::codec::{get_bool, get_id, get_int, get_opt_int, get_text, person_of, visibility_of};
use crate::rows_nesting::{IN_FORCE, SELECT as EDGE_SELECT, read as read_edge};
use crate::tx::Tx;

/// The key of a person in the rule crate: id and kind word of the stored row.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WhoKey(String, String);

impl WhoKey {
    /// The key of a person.
    #[must_use]
    pub fn of(p: &PersonRef) -> Self {
        Self(p.id.canonical(), format!("{:?}", p.art))
    }
}

/// What the rules do not need but the answers do: the name (for the order) and who may see the members.
pub struct Facts {
    pub name: String,
    pub visibility: Visibility,
    pub sensitive: bool,
    /// Whether the group is out of the trash (a trashed group is known only to hide its sensitivity).
    pub living: bool,
}

/// A direct, current membership: its id and its number in the group.
#[derive(Clone, Copy)]
pub struct Direct {
    pub id: ObjectId,
    pub sequence: i64,
}

/// Everything one request needs to know about the nesting of the store.
pub struct Loaded {
    pub tree: Tree<ObjectId, WhoKey>,
    pub facts: BTreeMap<ObjectId, Facts>,
    pub edges: Vec<Nesting>,
    pub persons: BTreeMap<WhoKey, PersonRef>,
    pub direct: BTreeMap<(ObjectId, WhoKey), Direct>,
}

/// Load the groups out of the trash and the edges in force; with `members`, the current memberships too.
///
/// # Errors
/// `Storage`.
pub async fn load(c: &Tx<'_>, limit: DepthLimit, members: bool) -> Result<Loaded> {
    let mut groups = Vec::new();
    let mut facts = BTreeMap::new();
    for r in c
        .query(
            "SELECT g.id, o.name, g.visibility, g.sensitive, g.mirror, o.deleted FROM group_group g \
             JOIN objects o ON o.id = g.id",
            vec![],
        )
        .await?
    {
        let id = get_id(&r, 0)?;
        let mut g = Group::new(id);
        g.sensitive = get_bool(&r, 3)?;
        g.mirror = get_bool(&r, 4)?;
        let living = get_opt_int(&r, 5)?.is_none();
        facts.insert(
            id,
            Facts {
                name: get_text(&r, 1)?,
                visibility: visibility_of(&get_text(&r, 2)?)?,
                sensitive: g.sensitive,
                living,
            },
        );
        if living {
            groups.push(g);
        }
    }
    let mut edges = Vec::new();
    for r in c
        .query(
            &format!("{EDGE_SELECT} WHERE {IN_FORCE} ORDER BY n.linked, n.id"),
            vec![],
        )
        .await?
    {
        edges.push(read_edge(&r)?);
    }
    let rule_edges = edges
        .iter()
        .map(|e| Edge::new(e.parent, e.child, crate::edge_mode::of(e.mode).rule()))
        .collect();
    let mut persons = BTreeMap::new();
    let mut direct = BTreeMap::new();
    let mut held = Vec::new();
    if members {
        for r in c
            .query(
                "SELECT m.grp, m.person_id, m.person_art, NULL, m.id, m.sequence FROM group_membership m \
                 JOIN objects og ON og.id = m.grp WHERE m.until IS NULL AND og.deleted IS NULL ORDER BY m.sequence",
                vec![],
            )
            .await?
        {
            let group = get_id(&r, 0)?;
            let who = person_of(&r, 1)?;
            let key = WhoKey::of(&who);
            held.push((group, key.clone()));
            direct.entry((group, key.clone())).or_insert(Direct {
                id: get_id(&r, 4)?,
                sequence: get_int(&r, 5)?,
            });
            persons.entry(key).or_insert(who);
        }
    }
    let tree =
        Tree::from_parts(Mode::Single, groups, rule_edges, Vec::new(), held).with_max_depth(limit);
    Ok(Loaded {
        tree,
        facts,
        edges,
        persons,
        direct,
    })
}
