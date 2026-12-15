//! A materialized index of stable (group, member) IDs. No paths are derived from screen text.
use anyhow::Result;
use kijanka::{
    model::*,
    review::{self, Keepers, Marks, Rule},
};
use std::{cmp::Reverse, collections::HashSet, path::Path, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row(pub usize, pub Option<usize>);
#[derive(Clone, Default)]
pub struct Query {
    pub filter: String,
    pub aliases: bool,
    pub groups: usize,
    pub files: usize,
}
pub const GROUPS: [&str; 3] = ["savings", "size", "copies"];
pub const FILES: [&str; 3] = ["name", "path", "modified"];
#[derive(Default)]
pub struct Index {
    ordered: Vec<(usize, Vec<usize>)>,
    pub available: Marks,
    pub potential: Vec<u64>,
    pub counts: Vec<usize>,
}
impl Index {
    pub fn build(data: &Results, q: &Query) -> Self {
        let mut index = Self::default();
        index.ordered.reserve(data.groups.len());
        index.counts.reserve(data.groups.len());
        index.potential.reserve(data.groups.len());
        if q.filter.is_empty() {
            index
                .available
                .reserve(data.groups.iter().map(|g| g.files.len()).sum());
        }
        let mut ids = HashSet::new();
        let needle = q.filter.to_lowercase();
        for (g, group) in data.groups.iter().enumerate() {
            let files = &group.files;
            ids.clear();
            let mut visible = Vec::with_capacity(files.len());
            // Always represent a shared inode by a protected name first.
            for (i, f) in files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.reference)
                .chain(files.iter().enumerate().filter(|(_, f)| !f.reference))
            {
                if !ids.insert(f.stamp.id) && !q.aliases {
                    continue;
                }
                if !needle.is_empty() && !show(&f.path).to_lowercase().contains(&needle) {
                    continue;
                }
                index.available.insert(f.path.clone());
                visible.push(i);
            }
            index.counts.push(ids.len());
            // The common case needs no second path set or per-inode map.
            // Fall back to the full accounting for aliases or external links.
            let potential = if ids.len() == files.len() && files.iter().all(|f| f.stamp.links == 1)
            {
                let candidates = files.iter().filter(|f| !f.reference).count();
                files[0]
                    .stamp
                    .size
                    .saturating_mul(candidates.min(files.len() - 1) as u64)
            } else {
                review::potential(group)
            };
            index.potential.push(potential);
            if visible.is_empty() {
                continue;
            }
            visible.sort_unstable_by(|&i, &j| {
                let a = &files[i];
                let b = &files[j];
                match q.files {
                    0 => a.path.file_name().cmp(&b.path.file_name()),
                    2 => b.stamp.mtime.cmp(&a.stamp.mtime),
                    _ => a.path.cmp(&b.path),
                }
                .then_with(|| a.path.cmp(&b.path))
            });
            index.ordered.push((g, visible));
        }
        index.ordered.sort_by_key(|(g, _)| {
            Reverse(match q.groups {
                1 => data.groups[*g].files[0].stamp.size,
                2 => index.counts[*g] as u64,
                _ => index.potential[*g],
            })
        });
        index
    }
}
#[derive(Default, Clone)]
pub struct Selection {
    pub marked: Marks,
    pub keepers: Keepers,
    pub logical: u64,
    pub savings: u64,
}
pub struct Draft {
    pub selection: Selection,
    pub summary: String,
}
pub fn suggest(
    data: &Results,
    current: &Selection,
    index: &Index,
    scope: Option<usize>,
    rule: &Rule,
    preferred: Option<&Path>,
    protect: bool,
) -> Result<Draft> {
    let scoped;
    let visible = if let Some(g) = scope {
        scoped = data.groups[g]
            .files
            .iter()
            .filter(|f| index.available.contains(&f.path))
            .map(|f| f.path.clone())
            .collect();
        &scoped
    } else {
        &index.available
    };
    let (marked, mut keepers) =
        review::apply(data, &current.marked, visible, rule, preferred, protect)?;
    let (mut logical, mut savings, mut groups, mut changed) = (0u64, 0u64, 0, 0);
    for (g, group) in data.groups.iter().enumerate() {
        let mut edits = 0;
        for f in &group.files {
            let set = marked.contains(&f.path);
            if set {
                logical = logical.saturating_add(f.stamp.size);
            }
            if set != current.marked.contains(&f.path) {
                edits += 1;
            }
        }
        if edits > 0 {
            groups += 1;
            changed += edits;
        }
        if (edits == 0
            || matches!(
                rule,
                Rule::Custom(..) | Rule::Invert | Rule::All | Rule::None
            ))
            && let Some(p) = current.keepers.get(&g)
            && !marked.contains(p)
        {
            keepers.insert(g, p.clone());
        }
        savings = savings.saturating_add(review::savings(group, &marked));
    }
    Ok(Draft {
        summary: format!(
            "Δ {changed} files · {groups} groups → {} marked · est. {}",
            marked.len(),
            bytes(savings)
        ),
        selection: Selection {
            marked,
            keepers,
            logical,
            savings,
        },
    })
}
#[derive(Default)]
pub struct Table {
    pub data: Arc<Results>,
    pub query: Query,
    pub index: Arc<Index>,
    pub selection: Arc<Selection>,
    pub rows: Vec<Row>,
    pub folded: HashSet<usize>,
    pub cursor: usize,
    pub offset: usize,
    pub hidden: usize,
}
impl Table {
    pub fn new(data: Results, aliases: bool) -> Self {
        let query = Query {
            aliases,
            ..Default::default()
        };
        let index = Index::build(&data, &query);
        let keepers = data
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                (
                    i,
                    g.files
                        .iter()
                        .min_by_key(|f| (!f.reference, &f.path))
                        .unwrap()
                        .path
                        .clone(),
                )
            })
            .collect();
        let mut t = Self {
            data: Arc::new(data),
            query,
            index: Arc::new(index),
            selection: Arc::new(Selection {
                keepers,
                ..Default::default()
            }),
            ..Default::default()
        };
        t.rebuild();
        t.cursor = usize::from(t.rows.len() > 1);
        t
    }
    pub fn rebuild(&mut self) {
        let old = self.row();
        self.rows.clear();
        for (g, ids) in &self.index.ordered {
            self.rows.push(Row(*g, None));
            if !self.folded.contains(g) {
                self.rows.extend(ids.iter().map(|&i| Row(*g, Some(i))));
            }
        }
        self.cursor = old
            .and_then(|r| {
                self.rows
                    .iter()
                    .position(|&a| a == r)
                    .or_else(|| self.rows.iter().position(|a| a.0 == r.0))
            })
            .unwrap_or(0);
        self.recount();
    }
    pub fn recount(&mut self) {
        self.hidden = self
            .selection
            .marked
            .difference(&self.index.available)
            .count();
    }
    pub fn row(&self) -> Option<Row> {
        self.rows.get(self.cursor).copied()
    }
    pub fn member(&self) -> Option<&Member> {
        let Row(g, i) = self.row()?;
        Some(&self.data.groups[g].files[i?])
    }
    pub fn jump(&mut self, next: bool) {
        if let Some(Row(g, _)) = self.row()
            && !self.index.ordered.is_empty()
        {
            let groups = &self.index.ordered;
            let pos = groups.iter().position(|a| a.0 == g).unwrap();
            let target = groups[(pos + if next { 1 } else { groups.len() - 1 }) % groups.len()].0;
            self.cursor = self.rows.iter().position(|r| r.0 == target).unwrap();
        }
    }
    pub fn fold(&mut self, value: Option<bool>) {
        if let Some(Row(g, _)) = self.row() {
            if value.unwrap_or(!self.folded.contains(&g)) {
                self.folded.insert(g);
            } else {
                self.folded.remove(&g);
            }
            self.rebuild();
        }
    }
    pub fn set_keeper(&mut self) -> Result<()> {
        let m = self
            .member()
            .ok_or_else(|| anyhow::anyhow!("Choose an unmarked file first"))?;
        anyhow::ensure!(
            !self.selection.marked.contains(&m.path),
            "Unmark this file before making it the keeper"
        );
        let path = m.path.clone();
        let g = self.row().unwrap().0;
        Arc::make_mut(&mut self.selection).keepers.insert(g, path);
        Ok(())
    }
    pub fn toggle(&mut self) -> Result<()> {
        let Some(Row(g, Some(i))) = self.row() else {
            self.fold(None);
            return Ok(());
        };
        let group = &self.data.groups[g];
        let f = &group.files[i];
        anyhow::ensure!(!f.reference, "Protected reference");
        let s = Arc::make_mut(&mut self.selection);
        let old = review::savings(group, &s.marked);
        if s.marked.remove(&f.path) {
            s.logical -= f.stamp.size;
            s.keepers.entry(g).or_insert_with(|| f.path.clone());
        } else {
            let survivor = group
                .files
                .iter()
                .filter(|other| other.path != f.path && !s.marked.contains(&other.path))
                .min_by_key(|other| (!other.reference, &other.path));
            let Some(k) = survivor else {
                anyhow::bail!("Last copy protected. Use Selection for an explicit override.")
            };
            if s.keepers.get(&g).is_none_or(|p| p == &f.path) {
                s.keepers.insert(g, k.path.clone());
            }
            s.marked.insert(f.path.clone());
            s.logical = s.logical.saturating_add(f.stamp.size);
        }
        s.savings = s
            .savings
            .saturating_sub(old)
            .saturating_add(review::savings(group, &s.marked));
        Ok(())
    }
}
