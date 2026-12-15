mod help;
mod input;
#[cfg(test)]
mod tests;
use crate::{
    config::{self, COMMANDS, Config},
    table::{self, Draft, Index, Table},
};
use anyhow::{Context, Result, bail, ensure};
use crossbeam_channel::{Receiver, Sender, bounded};
use kijanka::{
    actions::{self, Action, Plan},
    model::*,
    review::Rule,
    scan,
};
use ratatui::crossterm::event::{KeyCode as Key, KeyEvent, KeyModifiers};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Settings,
    Profiles,
    Rules,
    Custom,
    Actions,
    Transfer,
    Browser,
    Palette,
    Help,
    Details,
    Report,
    Review,
    Confirm,
}
#[derive(Clone, Copy, Debug)]
pub struct Panel {
    pub page: Page,
    pub pos: usize,
    pub horizontal: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Root(usize, Option<usize>),
    Option(usize),
    Preferred,
    Destination,
    Save,
    Rename,
    Criterion(usize),
    Filter,
}
impl Field {
    pub fn path(self) -> bool {
        matches!(self, Self::Root(..) | Self::Preferred | Self::Destination)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Root(r, _) => ROLES[r],
            Self::Option(i) => OPTIONS[i],
            Self::Preferred => "Preferred directory",
            Self::Destination => "Destination",
            Self::Save => "Save as profile",
            Self::Rename => "Rename profile",
            Self::Criterion(i) => CRITERIA[i],
            Self::Filter => "Filter paths",
        }
    }
}
pub struct Editor {
    pub field: Field,
    pub value: String,
    pub original: String,
    pub cursor: usize,
}
#[derive(Debug)]
enum Confirm {
    Scan,
    Quit,
    Delete(String),
    Overwrite(String),
    All,
    SampleRisk,
    Override,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Full {
    Results,
    Preview,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Tools,
    Results,
    Preview,
}
pub const TOOLS: [(&str, &str); 6] = [
    ("scan", "Hash scan"),
    ("settings", "Directories"),
    ("profiles", "Profiles"),
    ("select", "Selection"),
    ("actions", "Operations"),
    ("report", "Report"),
];
pub const ROLES: [&str; 3] = ["Include", "Reference", "Exclude"];
const OPTIONS: [&str; 18] = [
    "Recursive",
    "One filesystem",
    "Minimum bytes",
    "Maximum bytes",
    "Hash algorithm",
    "Extensions (comma list)",
    "Exclude extensions",
    "Exclude patterns",
    "Reveal aliases",
    "Use hash cache",
    "Prehash cache",
    "Cache min bytes",
    "Prehash min bytes",
    "Preferred keeper dir",
    "Strict validation",
    "Probabilistic search",
    "Interior blocks N",
    "Bytes per block M",
];
const CRITERIA: [&str; 5] = [
    "Full path  *backup*",
    "Name  *.jpg",
    "Directory  */old",
    "KB  >=1024",
    "Local date  >=2020-01-01 12:00",
];
const PRESETS: [(&str, Rule); 10] = [
    ("Keep longest path", Rule::Longest),
    ("Keep shortest path", Rule::Shortest),
    ("Keep biggest", Rule::Biggest),
    ("Keep smallest", Rule::Smallest),
    ("Keep newest", Rule::Newest),
    ("Keep oldest", Rule::Oldest),
    ("Keep preferred directory", Rule::Preferred),
    ("Select all", Rule::All),
    ("Deselect all", Rule::None),
    ("Invert selection", Rule::Invert),
];
fn check(b: bool) -> &'static str {
    if b { "[x]" } else { "[ ]" }
}

pub struct Browser {
    pub field: Field,
    pub path: PathBuf,
    pub dirs: Vec<PathBuf>,
}
#[derive(Default)]
pub struct Transfer {
    pub dest: Option<PathBuf>,
    pub copy: bool,
    pub preserve: bool,
    pub rename: bool,
}

// A fresh pair of channels is the identity of each job. Superseded filter
// requests drop their receivers; no stale response can reach a new request.
enum Outcome {
    Scanned(Table),
    Planned(Plan),
    Executed(Vec<String>),
    Browse(Browser),
    Completed(String, Vec<PathBuf>),
}
type Stop = Arc<AtomicBool>;
struct Job {
    stop: Stop,
    status: Receiver<String>,
    result: Receiver<Result<Outcome>>,
    started: Instant,
    progress: String,
    mutating: bool,
}
struct Pending<T> {
    rx: Receiver<Result<T>>,
}
impl<T: Send + 'static> Pending<T> {
    fn start(work: impl FnOnce() -> Result<T> + Send + 'static) -> Self {
        let (tx, rx) = bounded(1);
        thread::spawn(move || {
            let _ = tx.send(work());
        });
        Self { rx }
    }
    fn take(&self) -> Option<Result<T>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                Some(Err(anyhow::anyhow!("Worker failed")))
            }
            _ => None,
        }
    }
}

pub struct App {
    pub config: Config,
    pub table: Table,
    scanned_profile: Option<Profile>,
    pub done: bool,
    pub note: String,
    pub panels: Vec<Panel>,
    pub editor: Option<Editor>,
    pub focus: Focus,
    pub tool: usize,
    pub sidebar: bool,
    pub force_sidebar: bool,
    pub force_preview: bool,
    pub too_small: bool,
    pub preview: bool,
    pub full: Option<Full>,
    pub page_size: usize,
    pub width: u16,
    pub palette: String,
    pub browser: Option<Browser>,
    pub plan: Option<Plan>,
    pub report: Vec<String>,
    pub transfer: Transfer,
    pub scope: Option<usize>,
    pub protect: bool,
    pub draft: Option<Result<Draft>>,
    pub selecting: bool,
    confirm: Option<Confirm>,
    job: Option<Job>,
    quitting: bool,
    second: u64,
    indexing: Option<Pending<Index>>,
    reindex_at: Option<Instant>,
    suggestion: Option<Pending<Draft>>,
    suggest_at: Option<Instant>,
}
impl Drop for App {
    fn drop(&mut self) {
        self.interrupt();
    }
}
impl App {
    pub fn new(config: Config, scan_now: bool) -> Self {
        let mut app = Self {
            config,
            table: Table::default(),
            scanned_profile: None,
            done: false,
            note: String::new(),
            panels: vec![],
            editor: None,
            focus: Focus::Results,
            tool: 0,
            sidebar: true,
            force_sidebar: false,
            force_preview: false,
            too_small: false,
            preview: true,
            full: None,
            page_size: 12,
            width: 80,
            palette: String::new(),
            browser: None,
            plan: None,
            report: vec![],
            transfer: Transfer {
                preserve: true,
                ..Default::default()
            },
            scope: None,
            protect: true,
            draft: None,
            selecting: true,
            confirm: None,
            job: None,
            quitting: false,
            second: 0,
            indexing: None,
            reindex_at: None,
            suggestion: None,
            suggest_at: None,
        };
        if let Some(msg) = &app.config.warning {
            app.report = msg.lines().map(clean).collect();
            app.open(Page::Report);
            app.note = "Invalid configuration · read-only".into();
        } else if scan_now {
            app.scan();
        } else if app.config.current.include.is_empty() {
            app.open(Page::Settings);
        }
        app
    }
    pub fn panel(&self) -> Option<Panel> {
        self.panels.last().copied()
    }
    pub fn page(&self) -> Option<Page> {
        self.panel().map(|p| p.page)
    }
    pub fn pos(&self) -> usize {
        self.panel().map_or(0, |p| p.pos)
    }
    fn open(&mut self, page: Page) {
        self.panels.push(Panel {
            page,
            pos: 0,
            horizontal: 0,
        });
    }
    fn back(&mut self) {
        match self.page() {
            Some(Page::Review) => self.plan = None,
            Some(Page::Confirm) => self.confirm = None,
            Some(Page::Browser) => self.browser = None,
            _ => (),
        };
        self.panels.pop();
        self.refresh_suggestion();
    }
    fn workspace(&mut self) {
        self.panels.clear();
        self.editor = None;
        self.browser = None;
        self.confirm = None;
        self.plan = None;
        self.full = None;
        self.focus = Focus::Results;
        self.refresh_suggestion();
    }
    fn ask(&mut self, choice: Confirm) {
        self.confirm = Some(choice);
        self.open(Page::Confirm);
    }
    pub fn confirmation_key(&self) -> char {
        match self.confirm {
            Some(Confirm::All) => 'A',
            Some(Confirm::SampleRisk) => 'R',
            _ => 'Y',
        }
    }
    pub fn prompt(&self) -> String {
        match self.confirm.as_ref().unwrap() {
            Confirm::SampleRisk => {
                "Samples can miss differences. You may lose unique files.".into()
            }
            Confirm::Scan => "Discard marked files and start a new scan?".into(),
            Confirm::Quit => "Cancel active work and quit when safe?".into(),
            Confirm::Delete(n) => format!("Delete profile {n:?}?"),
            Confirm::Overwrite(n) => format!("Replace profile {n:?}?"),
            Confirm::All => "Remove EVERY original in one or more groups?".into(),
            Confirm::Override => {
                "Allow marking every copy? Reference protection stays active.".into()
            }
        }
    }
    fn confirm(&mut self) -> Result<()> {
        let c = self.confirm.take().unwrap();
        self.back();
        match c {
            Confirm::Quit => {
                if let Some(job) = &self.job {
                    self.quitting = true;
                    job.stop.store(true, Ordering::Relaxed);
                } else {
                    self.done = true;
                }
            }
            Confirm::Scan => self.scan(),
            Confirm::All => self.execute(),
            Confirm::SampleRisk => {
                self.plan.as_mut().unwrap().accept_sample_risk();
                self.confirm_last_copy();
            }
            Confirm::Override => {
                self.protect = false;
                self.refresh_suggestion();
            }
            Confirm::Delete(n) => {
                self.config.settings.profiles.remove(&n);
                self.workspace();
                self.save_config("Profile deleted")?;
            }
            Confirm::Overwrite(n) => self.save_profile(n)?,
        }
        Ok(())
    }
    fn save_config(&mut self, note: &str) -> Result<()> {
        self.config.persist()?;
        self.note = note.into();
        Ok(())
    }
    fn save_profile(&mut self, n: String) -> Result<()> {
        self.config
            .settings
            .profiles
            .insert(n, self.config.snapshot());
        self.config.transient = false;
        self.workspace();
        self.save_config("Profile saved")
    }
    fn start(
        &mut self,
        status: &str,
        mutating: bool,
        work: impl FnOnce(Stop, Sender<String>) -> Result<Outcome> + Send + 'static,
    ) {
        assert!(self.job.is_none());
        let (tx, rx) = bounded(1);
        let (progress, status_rx) = bounded(16);
        let stop = Stop::default();
        let token = stop.clone();
        thread::spawn(move || {
            let _ = tx.send(work(token, progress));
        });
        self.job = Some(Job {
            stop,
            status: status_rx,
            result: rx,
            started: Instant::now(),
            progress: status.into(),
            mutating,
        });
        self.second = 0;
    }
    fn scan(&mut self) {
        self.workspace();
        self.indexing = None;
        self.reindex_at = None;
        self.table = Table::default();
        self.report.clear();
        let p = self.config.current.clone();
        self.scanned_profile = Some(p.clone());
        self.start("Starting scan", false, move |stop, tx| {
            let start = Instant::now();
            let data = scan::run(&p, stop.clone(), tx.clone())?;
            let build = Instant::now();
            let _ = tx.try_send(format!("Building table · {} groups", data.groups.len()));
            let mut table = Table::new(data, p.aliases);
            let elapsed = build.elapsed();
            let rows = table.rows.len();
            let data = Arc::get_mut(&mut table.data).expect("table not yet shared");
            data.timings
                .push(format!("Table: {elapsed:.2?} · {rows} rows"));
            data.timings.push(format!("Total: {:.2?}", start.elapsed()));
            Ok(Outcome::Scanned(table))
        });
    }
    fn plan(&mut self, action: Action) -> Result<()> {
        ensure!(!self.table.selection.marked.is_empty(), "Mark files first");
        let mut scanned = self
            .scanned_profile
            .clone()
            .context("Rescan before acting")?;
        let current = &self.config.current;
        scanned.preferred = current.preferred.clone();
        scanned.custom = current.custom.clone();
        scanned.aliases = current.aliases;
        ensure!(
            &scanned == current,
            "Scan settings changed. Restore them or rescan before cleanup."
        );
        let strict = self.config.strict();
        let s = self.table.selection.clone();
        let data = self.table.data.clone();
        self.workspace();
        self.start("Checking action plan", false, move |_, _| {
            Ok(Outcome::Planned(actions::plan(
                &data, &s.marked, &s.keepers, action, strict,
            )?))
        });
        Ok(())
    }
    fn confirm_last_copy(&mut self) {
        if self.plan.as_ref().unwrap().all_copies {
            self.ask(Confirm::All);
        } else {
            self.execute();
        }
    }
    fn execute(&mut self) {
        let plan = self.plan.take().unwrap();
        self.indexing = None;
        self.reindex_at = None;
        self.workspace();
        self.table = Table::default();
        self.start("Validating files", true, move |stop, tx| {
            Ok(Outcome::Executed(actions::execute(plan, stop, tx)))
        });
    }
    fn finish(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Scanned(table) => {
                self.report = table.data.timings.clone();
                let warnings = table.data.warnings.len();
                self.report.extend(table.data.warnings.iter().cloned());
                self.note = if table.rows.is_empty() {
                    "No duplicates found".into()
                } else {
                    format!(
                        "Scan complete · {} group{}",
                        table.data.groups.len(),
                        if table.data.groups.len() == 1 {
                            ""
                        } else {
                            "s"
                        }
                    )
                };
                if warnings > 0 {
                    self.note.push_str(&format!(" · {warnings} warnings"));
                }
                self.note.push_str(&format!(
                    " · {} timings",
                    self.config.settings.key("report")
                ));
                self.table = table;
            }
            Outcome::Executed(report) => {
                self.workspace();
                self.report = report;
                self.open(Page::Report);
                self.note = "Batch ended · rescan before further operations".into();
            }
            Outcome::Planned(mut plan) => {
                self.workspace();
                plan.lines.insert(
                    1,
                    format!(
                        "{} hidden marks included · Esc to edit · {} sets keeper in results",
                        self.table.hidden,
                        self.config.settings.key("keeper")
                    ),
                );
                if self.table.hidden > 0 {
                    let mut hidden: Vec<_> = self
                        .table
                        .selection
                        .marked
                        .difference(&self.table.index.available)
                        .map(|p| clean(&format!("HIDDEN {p:?}")))
                        .collect();
                    hidden.sort();
                    plan.lines.splice(4..4, hidden);
                }
                self.plan = Some(plan);
                self.open(Page::Review);
            }
            Outcome::Browse(browser) => {
                if self.page() != Some(Page::Browser) {
                    self.open(Page::Browser);
                }
                self.browser = Some(browser);
                self.panels.last_mut().unwrap().pos = 0;
            }
            Outcome::Completed(value, choices) => {
                if let Some(e) = &mut self.editor {
                    e.cursor = value.len();
                    e.value = value;
                    self.note = choices
                        .iter()
                        .take(6)
                        .filter_map(|p| p.file_name())
                        .map(|p| show(p.as_ref()))
                        .collect::<Vec<_>>()
                        .join("  ");
                }
            }
        }
    }
    pub fn progress(&self) -> Option<String> {
        self.job.as_ref().map(|j| {
            format!(
                "{}s  {}{}",
                j.started.elapsed().as_secs(),
                if j.stop.load(Ordering::Relaxed) {
                    "Stopping… "
                } else {
                    ""
                },
                j.progress
            )
        })
    }
    pub fn waiting(&self) -> bool {
        self.indexing.is_some() || self.reindex_at.is_some()
    }
    pub fn interrupt(&mut self) {
        if let Some(job) = self.job.take() {
            job.stop.store(true, Ordering::Relaxed);
            // Avoid abandoning a publishing operation mid-step on terminal loss.
            if job.mutating {
                let _ = job.result.recv();
            }
        }
        self.done = true;
    }
    pub fn tick(&mut self) -> bool {
        let mut dirty = false;
        if let Some(job) = &mut self.job {
            if job.started.elapsed().as_secs() != self.second {
                self.second = job.started.elapsed().as_secs();
                dirty = true;
            }
            if let Some(msg) = job.status.try_iter().last() {
                job.progress = clean(&msg);
                dirty = true;
            }
            let result = match job.result.try_recv() {
                Ok(r) => Some(r),
                Err(crossbeam_channel::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!(
                    "Worker interrupted; verify filesystem state before retrying"
                ))),
                _ => None,
            };
            if let Some(result) = result {
                let j = self.job.take().unwrap();
                dirty = true;
                // A Y intended for a quit prompt must never reach a newly
                // completed cleanup plan, even when both arrive together.
                let quit_prompt = matches!(self.confirm, Some(Confirm::Quit));
                if j.stop.load(Ordering::Relaxed) && !j.mutating {
                    self.note = "Cancelled".into();
                } else {
                    match result {
                        Ok(o) => self.finish(o),
                        Err(e) => {
                            self.note = clean(&format!("Failed: {e:#}"));
                            self.report = vec![self.note.clone()];
                        }
                    }
                }
                if quit_prompt && self.confirm.is_none() {
                    self.ask(Confirm::Quit);
                }
                if self.quitting {
                    self.done = true;
                }
            }
        }
        if self.indexing.is_none() && self.reindex_at.is_some_and(|t| Instant::now() >= t) {
            self.reindex_at = None;
            let data = self.table.data.clone();
            let q = self.table.query.clone();
            self.indexing = Some(Pending::start(move || Ok(Index::build(&data, &q))));
        }
        if let Some(result) = self.indexing.as_ref().and_then(Pending::take) {
            self.indexing = None;
            if self.reindex_at.is_some() {
                return true;
            }
            match result {
                Ok(index) => {
                    self.table.index = Arc::new(index);
                    self.table.rebuild();
                }
                Err(e) => {
                    self.table = Table::default();
                    self.note = e.to_string();
                }
            }
            dirty = true;
        }
        if self.suggestion.is_none() && self.suggest_at.is_some_and(|t| Instant::now() >= t) {
            self.suggest_at = None;
            if let Some(rule) = self.rule() {
                let (data, current, index) = (
                    self.table.data.clone(),
                    self.table.selection.clone(),
                    self.table.index.clone(),
                );
                let scope = self.scope;
                let preferred = self.config.current.preferred.clone();
                let protect = self.protect;
                self.suggestion = Some(Pending::start(move || {
                    table::suggest(
                        &data,
                        &current,
                        &index,
                        scope,
                        &rule,
                        preferred.as_deref(),
                        protect,
                    )
                }));
            }
        }
        if let Some(result) = self.suggestion.as_ref().and_then(Pending::take) {
            self.suggestion = None;
            if self.suggest_at.is_none() && self.rule().is_some() {
                self.draft = Some(result);
            }
            dirty = true;
        }
        dirty
    }
    fn reindex(&mut self) {
        self.reindex_at = Some(Instant::now() + Duration::from_millis(55));
    }
    fn rule(&self) -> Option<Rule> {
        match self.page() {
            Some(Page::Rules) => PRESETS.get(self.pos()).map(|x| x.1.clone()),
            Some(Page::Custom) => {
                let mut c = self.config.current.custom.clone();
                if let Some(Editor {
                    field: Field::Criterion(i),
                    value,
                    ..
                }) = &self.editor
                {
                    c.enabled[*i] = true;
                    c.values[*i] = value.clone();
                }
                Some(Rule::Custom(c, self.selecting))
            }
            _ => None,
        }
    }
    fn refresh_suggestion(&mut self) {
        self.draft = None;
        self.suggest_at = self
            .rule()
            .map(|_| Instant::now() + Duration::from_millis(50));
    }
    fn apply(&mut self) -> Result<()> {
        let d = self.draft.take().context("Waiting for selection preview")?;
        match d {
            Ok(d) => {
                self.table.selection = Arc::new(d.selection);
                self.table.recount();
                self.workspace();
                self.note = d.summary;
            }
            Err(e) => {
                self.draft = Some(Err(e));
                bail!("Correct the highlighted rule");
            }
        }
        Ok(())
    }
    pub fn roots(&self) -> impl Iterator<Item = (usize, usize, &PathBuf)> {
        let p = &self.config.current;
        [&p.include, &p.reference, &p.exclude]
            .into_iter()
            .enumerate()
            .flat_map(|(r, v)| v.iter().enumerate().map(move |(i, p)| (r, i, p)))
    }
    fn role_mut(&mut self, r: usize) -> &mut Vec<PathBuf> {
        let p = &mut self.config.current;
        match r {
            0 => &mut p.include,
            1 => &mut p.reference,
            _ => &mut p.exclude,
        }
    }
    fn root(&self) -> Option<(usize, usize, PathBuf)> {
        self.roots()
            .nth(self.pos().checked_sub(3)?)
            .map(|(r, i, p)| (r, i, p.clone()))
    }
    fn selected_profile(&self) -> Result<String> {
        self.config
            .settings
            .profiles
            .keys()
            .nth(
                self.pos()
                    .checked_sub(1)
                    .context("Highlight a named profile")?,
            )
            .cloned()
            .context("No profile")
    }
    pub fn palette_entries(&self) -> Vec<&'static (&'static str, char, &'static str)> {
        let needle = self.palette.to_lowercase();
        COMMANDS
            .iter()
            .filter(|(cmd, _, desc)| format!("{cmd} {desc}").to_lowercase().contains(&needle))
            .collect()
    }
    pub fn items(&self) -> Vec<String> {
        let p = &self.config.current;
        match self.page().unwrap() {
            Page::Settings => {
                let mut lines: Vec<_> = ROLES.iter().map(|s| format!("+ {s} directory")).collect();
                lines.extend(
                    self.roots()
                        .map(|(r, _, path)| format!("{:<10} {}", ROLES[r], show(path))),
                );
                let vals = [
                    check(p.recursive).into(),
                    check(p.one_fs).into(),
                    p.min.to_string(),
                    p.max.to_string(),
                    if p.sampled {
                        "BLAKE3 (sampled)".into()
                    } else {
                        format!("{:?}", p.algorithm)
                    },
                    p.extensions.join(","),
                    p.exclude_extensions.join(","),
                    p.exclude_patterns.join(","),
                    check(p.aliases).into(),
                    check(p.cache).into(),
                    if p.sampled {
                        "Full mode only".into()
                    } else {
                        check(p.prehash).into()
                    },
                    p.cache_min.to_string(),
                    p.prehash_min.to_string(),
                    p.preferred.as_deref().map(show).unwrap_or_default(),
                    check(self.config.strict()).into(),
                    check(p.sampled).into(),
                    p.sample.blocks.to_string(),
                    p.sample.block_bytes.to_string(),
                ];
                lines.extend(
                    OPTIONS
                        .iter()
                        .zip(vals)
                        .map(|(a, b)| format!("{a:<25} {b}")),
                );
                lines.push(format!(
                    "Preview on next launch    {}",
                    self.config.settings.protocol
                ));
                lines.push("Start scan".into());
                lines
            }
            Page::Profiles => std::iter::once("+ Save current setup as…".into())
                .chain(self.config.settings.profiles.keys().cloned())
                .collect(),
            Page::Rules => PRESETS
                .iter()
                .map(|x| x.0.to_string())
                .chain(["Custom Select / Unselect…".into()])
                .collect(),
            Page::Custom => {
                let c = &p.custom;
                let mut lines: Vec<_> = CRITERIA
                    .iter()
                    .enumerate()
                    .map(|(i, name)| format!("{} {name}: {}", check(c.enabled[i]), c.values[i]))
                    .collect();
                lines.extend([
                    format!("{} Regex instead of wildcard", check(c.regex)),
                    format!("{} Case sensitive", check(c.sensitive)),
                    format!("{} Remember expressions", check(c.remember)),
                    format!("{} Unselect instead of select", check(!self.selecting)),
                    "Apply selection".into(),
                ]);
                lines
            }
            Page::Actions => [
                "Trash",
                "Move / copy…",
                "Replace with hardlinks",
                "Replace with symlinks",
                "PERMANENT DELETE",
            ]
            .map(String::from)
            .to_vec(),
            Page::Transfer => {
                let m = &self.transfer;
                vec![
                    format!(
                        "Destination: {}",
                        m.dest.as_deref().map(show).unwrap_or_default()
                    ),
                    format!("{} Copy instead of move", check(m.copy)),
                    format!("{} Preserve folder structure", check(m.preserve)),
                    format!("{} Rename on conflict", check(m.rename)),
                    "Review transfer".into(),
                ]
            }
            Page::Browser => {
                let b = self.browser.as_ref().unwrap();
                std::iter::once(format!("Use {}", show(&b.path)))
                    .chain(["..".into()])
                    .chain(b.dirs.iter().map(|p| show(p.file_name().unwrap().as_ref())))
                    .collect()
            }
            Page::Help | Page::Palette => self
                .palette_entries()
                .iter()
                .map(|(cmd, _, d)| {
                    let k = self.config.settings.key(cmd);
                    format!(
                        "{:<7} {d}",
                        if k == ' ' {
                            "Space".to_string()
                        } else {
                            k.to_string()
                        }
                    )
                })
                .collect(),
            Page::Details => {
                if let Some(f) = self.table.member() {
                    vec![
                        show(&f.path),
                        format!(
                            "{} · device/inode {:?} · links {}",
                            bytes(f.stamp.size),
                            f.stamp.id,
                            f.stamp.links
                        ),
                        format!(
                            "{} {}",
                            self.table.data.sampling.map_or_else(
                                || format!("{:?}", self.table.data.algorithm),
                                |s| s.label()
                            ),
                            self.table.data.groups[self.table.row().unwrap().0].hash
                        ),
                        format!("Modified {}", crate::ui::time(f)),
                        if f.reference {
                            "Protected reference".into()
                        } else {
                            "Candidate".into()
                        },
                    ]
                } else {
                    vec![]
                }
            }
            Page::Confirm => vec![self.prompt()],
            Page::Report | Page::Review => vec![],
        }
    }
    fn count(&self) -> usize {
        match self.page() {
            Some(Page::Review) => self.plan.as_ref().unwrap().lines.len(),
            Some(Page::Report) => self.report.len(),
            Some(Page::Browser) => self.browser.as_ref().unwrap().dirs.len() + 2,
            _ => self.items().len(),
        }
    }
}
