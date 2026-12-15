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
        let grouped = data.evidence.tool().grouped();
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
        let mut first_paths = Vec::with_capacity(data.groups.len());
        let needle = q.filter.to_lowercase();
        for (g, group) in data.groups.iter().enumerate() {
            let files = &group.files;
            first_paths.push(files.iter().map(|f| &f.path).min().unwrap());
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
            let potential = if data.evidence.tool().metadata_match() || data.evidence.tool().media()
            {
                review::potential(group)
            } else if !grouped {
                0
            } else if ids.len() == files.len() && files.iter().all(|f| f.stamp.links == 1) {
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
        if !grouped {
            // Flat scans keep Core's size ranking unless the user selects
            // an explicit sort. Stable native paths break ties.
            index.ordered.sort_by(|(g, _), (h, _)| {
                let a = &data.groups[*g].files[0];
                let b = &data.groups[*h].files[0];
                match q.files {
                    1 => a.path.file_name().cmp(&b.path.file_name()),
                    2 => a.path.cmp(&b.path),
                    3 => b.stamp.mtime.cmp(&a.stamp.mtime),
                    4 => b.stamp.size.cmp(&a.stamp.size),
                    _ => match data.evidence {
                        Evidence::BigFiles { smallest: true, .. } => {
                            a.stamp.size.cmp(&b.stamp.size)
                        }
                        Evidence::BigFiles { .. } => b.stamp.size.cmp(&a.stamp.size),
                        _ => a.path.cmp(&b.path),
                    },
                }
                .then_with(|| a.path.cmp(&b.path))
            });
            return index;
        }
        index.ordered.sort_by_key(|(g, _)| {
            (
                Reverse(match q.groups {
                    1 => data.groups[*g]
                        .files
                        .iter()
                        .map(|m| m.stamp.size)
                        .max()
                        .unwrap(),
                    2 => index.counts[*g] as u64,
                    _ => index.potential[*g],
                }),
                first_paths[*g],
            )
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
            "Δ {changed} files · {groups} {} → {} marked · est. {}",
            if data.evidence.tool().grouped() {
                "groups"
            } else {
                "items"
            },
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
        let grouped = data.evidence.tool().grouped();
        let keepers = data
            .groups
            .iter()
            .enumerate()
            .filter(|_| grouped)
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
        t.cursor = usize::from(grouped && t.rows.len() > 1);
        t
    }
    /// Called off the UI thread after the file worker finishes. Only surviving
    /// scan paths are eligible; discovering new copies requires a fresh scan.
    pub fn reconcile(&mut self, mut result: kijanka::actions::Execution) -> Vec<String> {
        let old_row = self.row();
        let old_path = self.member().map(|m| m.path.clone());
        let mut cursor = None;
        let mut selection = Selection::default();
        let mut folded = HashSet::new();
        let data = Arc::make_mut(&mut self.data);
        let mut groups = Vec::with_capacity(data.groups.len());
        for (old, mut group) in std::mem::take(&mut data.groups).into_iter().enumerate() {
            if let Some(update) = result.updates.remove(&old) {
                let Some(files) = update else {
                    result.lines.push(format!(
                        "Group {} removed from view: uncertain state; rescan before retrying",
                        old + 1
                    ));
                    continue;
                };
                if files.is_empty()
                    || (data.evidence.tool().grouped()
                        && !kijanka::scan::eligible(&files, &data.references))
                {
                    continue;
                }
                group.files = files;
            }
            let g = groups.len();
            if self.folded.contains(&old) {
                folded.insert(g);
            }
            if old_row.is_some_and(|row| row.0 == old) {
                cursor = Some(Row(
                    g,
                    group
                        .files
                        .iter()
                        .position(|f| Some(&f.path) == old_path.as_ref()),
                ));
            }
            let keeper = self.selection.keepers.get(&old);
            for f in &group.files {
                if self.selection.marked.contains(&f.path) && !result.completed.contains(&f.path) {
                    selection.marked.insert(f.path.clone());
                    selection.logical = selection.logical.saturating_add(f.stamp.size);
                }
            }
            if data.evidence.tool().grouped()
                && let Some(f) = group
                    .files
                    .iter()
                    .filter(|f| !selection.marked.contains(&f.path))
                    .min_by_key(|f| (Some(&f.path) != keeper, !f.reference, &f.path))
            {
                selection.keepers.insert(g, f.path.clone());
            }
            selection.savings = selection
                .savings
                .saturating_add(review::savings(&group, &selection.marked));
            groups.push(group);
        }
        if !data.findings.is_empty() || !data.details.is_empty() {
            let paths: HashSet<_> = groups
                .iter()
                .flat_map(|g| g.files.iter().map(|f| &f.path))
                .collect();
            data.findings.retain(|p, _| paths.contains(p));
            data.details.retain(|p, _| paths.contains(p));
        }
        data.groups = groups;
        self.index = Arc::new(Index::build(data, &self.query));
        self.selection = Arc::new(selection);
        self.folded = folded;
        self.rows.clear();
        let fallback = self.cursor;
        self.rebuild();
        self.cursor = cursor
            .and_then(|row| {
                self.rows
                    .iter()
                    .position(|r| *r == row)
                    .or_else(|| self.rows.iter().position(|r| r.0 == row.0))
            })
            .unwrap_or_else(|| fallback.min(self.rows.len().saturating_sub(1)));
        result.lines
    }

    pub fn rebuild(&mut self) {
        let old = self.row();
        self.rows.clear();
        for (g, ids) in &self.index.ordered {
            if self.data.evidence.tool().grouped() {
                self.rows.push(Row(*g, None));
            }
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
        if !self.data.evidence.tool().grouped() {
            return;
        }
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
            if self.data.evidence.tool().grouped() {
                s.keepers.entry(g).or_insert_with(|| f.path.clone());
            }
        } else {
            if self.data.evidence.tool().grouped() {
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
