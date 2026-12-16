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
    Preflight,
    Profiles,
    Rules,
    Custom,
    Actions,
    Transfer,
    Browser,
    Palette,
    Help,
    PanelHelp,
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
    MediaRisk,
    ReferenceLinks,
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
pub const ROLES: [&str; 3] = ["Include", "Reference", "Exclude"];
const OPTIONS: &[&str] = &[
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
    "Preview on next launch",
    "Start scan",
    "File limit",
    "Smallest first",
    "Temporary suffixes",
    "Also NUL-filled files",
    "Also non-graphic bytes",
    "Case-sensitive names",
    "Also require same size",
    "PDF",
    "Audio",
    "Images",
    "Archives",
    "Fonts",
    "Markup and data",
    "Video · probe",
    "Video · decode",
    "Include extensionless",
    "Lowercase extensions",
    "Remove emoji",
    "Trim surrounding space",
    "Remove non-ASCII",
    "Restrict punctuation",
    "Allowed punctuation",
    "Collapse repeated marks",
    "Image hash",
    "Resize filter",
    "Hash size",
    "Maximum distance",
    "Geometry",
    "Skip equal sizes",
    "Skip equal resolutions",
    "Match by audio",
    "Visual tolerance",
    "Skip opening (s)",
    "Window seconds",
    "Window count",
    "Detect borders",
    "Duration tolerance %",
    "Matching windows %",
    "Subclip coverage %",
    "Skip equal sizes",
    "Skip equal resolutions",
    "Audio coverage %",
    "Audio length ratio %",
    "Minimum audio (s)",
    "Audio score × 100",
    "Contact sheet frames",
    "Single-frame offset %",
    "Match by content",
    "Title",
    "Artist",
    "Year",
    "Length",
    "Genre",
    "Bitrate",
    "Approximate tags",
    "Filter by title",
    "Min segment × 100",
    "Max score × 100",
    "Mode",
    "Output codec",
    "Encoder",
    "Quality",
    "Require smaller",
    "Limit dimensions",
    "Max width",
    "Max height",
    "Denoise HQDN3D",
    "Denoise strength",
    "Crop threshold",
    "Border coverage %",
    "Crop samples",
    "Minimum crop (px)",
    "Replace original",
    "Replace original",
    "Keep EXIF tags",
    "Excluded codecs",
    "Crop: automatic codec",
    "FFmpeg template",
];
const CRITERIA: [&str; 5] = [
    "Full path  *backup*",
    "Name  *.jpg",
    "Directory  */old",
    "KB  >=1024",
    "Local date  >=2020-01-01 12:00",
];
#[derive(Clone, Copy)]
enum Command {
    Workspace(&'static str),
    Preset(usize, &'static str),
    Custom,
    Operation(Operation, &'static str),
    Switch(Tool),
}

impl Command {
    fn name(self) -> String {
        match self {
            Self::Workspace(id) | Self::Operation(_, id) => id.into(),
            Self::Switch(tool) => tool.id(),
            Self::Preset(_, name) => name.into(),
            Self::Custom => "custom".into(),
        }
    }
}

const OPERATIONS: &[(Operation, &str, &str)] = &[
    (Operation::Transfer, "move", "Move files"),
    (Operation::Transfer, "copy", "Copy files"),
    (Operation::Hardlink, "hardlink", "Replace with hardlinks"),
    (Operation::Symlink, "symlink", "Replace with symlinks"),
    (Operation::Delete, "delete", "PERMANENT DELETE"),
    (Operation::Rename, "rename", "Apply suggested names"),
    (
        Operation::CleanExif,
        "clean-exif",
        "Remove reviewed EXIF tags",
    ),
    (Operation::Optimize, "optimize", "Optimize videos"),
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
    Preflight(scan::Preflight, bool),
    Scanned(Table),
    Planned(Plan),
    Saved(Box<Config>, &'static str),
    Executed(Table, Vec<String>),
    Browse(Browser),
    Completed(String, Vec<PathBuf>),
}
type Stop = Arc<AtomicBool>;
#[derive(Clone, Copy, PartialEq, Eq)]
enum JobKind {
    Read,
    Mutation,
    Save,
}
struct Job {
    stop: Stop,
    status: Receiver<String>,
    result: Receiver<Result<Outcome>>,
    started: Instant,
    progress: String,
    kind: JobKind,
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
    pub preflight: Option<scan::Preflight>,
    auto_start: bool,
    pub done: bool,
    pub note: String,
    pub panels: Vec<Panel>,
    pub editor: Option<Editor>,
    pub focus: Focus,
    pub tool_cursor: usize,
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
            preflight: None,
            auto_start: false,
            done: false,
            note: String::new(),
            panels: vec![],
            editor: None,
            focus: Focus::Results,
            tool_cursor: 0,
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
        app.sync_tool_cursor();
        if let Some(msg) = &app.config.warning {
            app.report = msg.lines().map(clean).collect();
            app.open(Page::Report);
            app.note = "Invalid configuration · read-only".into();
        } else if scan_now {
            app.prepare_scan(true);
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
            Some(Page::Preflight) => {
                self.auto_start = false;
                self.preflight = None;
            }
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
        self.auto_start = false;
        self.preflight = None;
        self.full = None;
        self.focus = Focus::Results;
        self.refresh_suggestion();
    }
    fn sync_tool_cursor(&mut self) {
        self.tool_cursor = Tool::all()
            .iter()
            .position(|t| *t == self.config.current.tool)
            .unwrap();
    }
    fn reset_results(&mut self) {
        // Dropping pending receivers prevents late filter/rule results from
        // ever reaching a different tool (even after switching back).
        self.indexing = None;
        self.reindex_at = None;
        self.suggestion = None;
        self.suggest_at = None;
        self.draft = None;
        self.scope = None;
        self.scanned_profile = None;
        self.report.clear();
        self.table = Table::default();
        self.transfer = Transfer {
            preserve: true,
            ..Default::default()
        };
        self.sync_tool_cursor();
    }
    fn switch_tool(&mut self, tool: Tool) -> Result<()> {
        ensure!(self.job.is_none(), "Wait for the current job");
        if tool != self.config.current.tool {
            ensure!(
                self.table.selection.marked.is_empty(),
                "Clear marks before switching tools"
            );
            self.config.current.tool = tool;
            self.reset_results();
        }
        if self.page() != Some(Page::Settings) {
            self.workspace();
            self.open(Page::Settings);
        }
        self.note = match tool {
            Tool::Sampled => "SAMPLED: differences outside the blocks can be missed".into(),
            _ => format!("{} · review options before scanning", tool.label()),
        };
        Ok(())
    }
    fn ask(&mut self, choice: Confirm) {
        self.confirm = Some(choice);
        self.open(Page::Confirm);
    }
    pub fn confirmation_key(&self) -> char {
        match self.confirm {
            Some(Confirm::All) => 'A',
            Some(Confirm::SampleRisk) => 'R',
            Some(Confirm::MediaRisk) => 'U',
            Some(Confirm::ReferenceLinks) => 'L',
            _ => 'Y',
        }
    }
    pub fn prompt(&self) -> String {
        match self.confirm.as_ref().unwrap() {
            Confirm::SampleRisk => {
                "Samples can miss differences. You may lose unique files.".into()
            }
            Confirm::MediaRisk => {
                "Similar media can be unique. This is NOT a duplicate check.".into()
            }
            Confirm::ReferenceLinks => {
                "Writes through links can change protected references. Allow links?".into()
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
            Confirm::Scan => self.begin_scan(),
            Confirm::All => self.execute(),
            Confirm::ReferenceLinks => {
                let plan = self.plan.as_mut().unwrap();
                // For sampled links this prompt is only reachable via R.
                // Commit both acknowledgments together so Esc resets the chain.
                plan.accept_sample_risk();
                plan.accept_reference_links();
                self.confirm_link_or_execute();
            }
            Confirm::MediaRisk => {
                self.plan.as_mut().unwrap().accept_media_risk();
                self.confirm_link_or_execute();
            }
            Confirm::SampleRisk => {
                if !self.plan.as_ref().unwrap().requires_reference_consent() {
                    self.plan.as_mut().unwrap().accept_sample_risk();
                }
                self.confirm_link_or_execute();
            }
            Confirm::Override => {
                self.protect = false;
                self.refresh_suggestion();
            }
            Confirm::Delete(n) => {
                let mut next = self.config.clone();
                next.settings.profiles.remove(&n);
                self.save_config(next, "Profile deleted")?;
            }
            Confirm::Overwrite(n) => self.save_profile(n)?,
        }
        Ok(())
    }
    pub fn saving(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(|job| job.kind == JobKind::Save)
    }
    // The exclusive job slot also locks profile edits. Publish the entire
    // snapshot (including the external-change baseline) only after success.
    fn save_config(&mut self, mut next: Config, note: &'static str) -> Result<()> {
        ensure!(self.job.is_none(), "Wait for the current job");
        self.workspace();
        self.start("Saving profile…", JobKind::Save, move |_, _| {
            next.persist().context("Could not save profiles")?;
            Ok(Outcome::Saved(Box::new(next), note))
        });
        Ok(())
    }
    fn save_profile(&mut self, n: String) -> Result<()> {
        let mut next = self.config.clone();
        next.settings.profiles.insert(n, next.snapshot());
        next.transient = false;
        self.save_config(next, "Profile saved")
    }
    fn start(
        &mut self,
        status: &str,
        kind: JobKind,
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
            kind,
        });
        self.second = 0;
    }
    fn prepare_scan(&mut self, auto: bool) {
        let p = self.config.current.clone();
        self.start("Checking scan roots", JobKind::Read, move |_, _| {
            Ok(Outcome::Preflight(scan::preflight(&p)?, auto))
        });
    }
    // --scan still starts unattended, after the initial preflight frame.
    pub fn after_draw(&mut self) -> bool {
        if self.auto_start && self.page() == Some(Page::Preflight) {
            self.begin_scan();
            return true;
        }
        false
    }
    fn begin_scan(&mut self) {
        let review = self.preflight.take().expect("reviewed scan roots");
        self.workspace();
        self.reset_results();
        self.report = review.lines.clone();
        let p = self.config.current.clone();
        self.scanned_profile = Some(p.clone());
        self.start("Starting scan", JobKind::Read, move |stop, tx| {
            let start = Instant::now();
            let data = scan::run_reviewed(&p, stop.clone(), tx.clone(), Some(&review))?;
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
            &scanned == current && self.table.data.evidence == scanned.evidence(),
            "Scan settings changed. Restore them or rescan before cleanup."
        );
        let strict = self.config.strict();
        let s = self.table.selection.clone();
        let data = self.table.data.clone();
        self.workspace();
        self.start("Checking action plan", JobKind::Read, move |_, _| {
            Ok(Outcome::Planned(actions::plan(
                &data, &s.marked, &s.keepers, action, strict,
            )?))
        });
        Ok(())
    }
    fn confirm_link_or_execute(&mut self) {
        if self.plan.as_ref().unwrap().requires_reference_consent() {
            self.ask(Confirm::ReferenceLinks);
        } else if self.plan.as_ref().unwrap().all_copies {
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
        let mut table = std::mem::take(&mut self.table);
        self.start("Validating files", JobKind::Mutation, move |stop, tx| {
            let result = actions::execute_with_updates(plan, stop, tx.clone());
            let _ = tx.try_send("Updating remaining groups".into());
            let lines = table.reconcile(result);
            Ok(Outcome::Executed(table, lines))
        });
    }
    fn finish(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Saved(config, note) => {
                self.config = *config;
                self.note = note.into();
            }
            Outcome::Preflight(review, auto) => {
                if self.confirm.is_none() {
                    self.preflight = Some(review);
                    self.auto_start = auto;
                    self.open(Page::Preflight);
                }
            }
            Outcome::Scanned(table) => {
                let roots = std::mem::take(&mut self.report);
                self.report = table.data.timings.clone();
                let warnings = table.data.warnings.len();
                // Preflight warnings are also returned by the scan.
                let seen: std::collections::HashSet<_> = roots.iter().collect();
                self.report.extend(
                    table
                        .data
                        .warnings
                        .iter()
                        .filter(|w| !seen.contains(w))
                        .cloned(),
                );
                self.report.extend(roots);
                self.note = if !table.data.evidence.tool().grouped() {
                    let count = table.data.groups.len();
                    format!(
                        "Scan complete · {count} item{}",
                        if count == 1 { "" } else { "s" }
                    )
                } else if table.rows.is_empty() && table.data.evidence.tool().media() {
                    "No similar groups found".into()
                } else if table.rows.is_empty() {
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
            Outcome::Executed(table, report) => {
                self.workspace();
                self.table = table;
                self.report = report;
                self.open(Page::Report);
                let count = self.table.data.groups.len();
                self.note = format!(
                    "Batch ended · {count} {}{} left · rescan to discover new paths",
                    if self.config.current.tool.grouped() {
                        "group"
                    } else {
                        "item"
                    },
                    if count == 1 { "" } else { "s" }
                );
            }
            Outcome::Planned(mut plan) => {
                self.workspace();
                plan.lines.insert(
                    1,
                    format!(
                        "{} hidden marks included · Esc to edit{}",
                        self.table.hidden,
                        if self.config.current.tool.grouped() {
                            format!(
                                " · {} sets keeper in results",
                                self.config.settings.key("keeper")
                            )
                        } else {
                            String::new()
                        }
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
        if self.saving() && self.quitting {
            return Some("Waiting for profile save before quitting…".into());
        }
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
            if job.kind != JobKind::Read {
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
                if j.stop.load(Ordering::Relaxed) && j.kind == JobKind::Read {
                    self.note = "Cancelled".into();
                } else {
                    match result {
                        Ok(o) => self.finish(o),
                        Err(e) => {
                            if j.kind == JobKind::Save {
                                // Keep the previous state and make a failed pending
                                // save visible even if quit was requested.
                                self.quitting = false;
                                self.workspace();
                                self.open(Page::Report);
                            }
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
    pub fn presets(&self) -> &'static [(&'static str, Rule)] {
        if self.config.current.tool.grouped() {
            &PRESETS
        } else {
            &PRESETS[7..]
        }
    }

    pub fn command_available(&self, id: &str) -> bool {
        let tool = self.config.current.tool;
        match id {
            "keeper" | "aliases" | "groups" | "next" | "previous" | "selection_scope" => {
                tool.grouped()
            }
            "selection_override" => matches!(tool, Tool::Hash | Tool::Sampled),
            "trash" => tool.operations().contains(&Operation::Trash),
            "preview" | "image" => !matches!(
                tool,
                Tool::InvalidSymlinks | Tool::EmptyFolders | Tool::SameMusic
            ),
            _ => true,
        }
    }

    fn rule(&self) -> Option<Rule> {
        match self.page() {
            Some(Page::Rules) => self.presets().get(self.pos()).map(|x| x.1.clone()),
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
    fn palette_entries(&self) -> Vec<(Command, String)> {
        let needle = self.palette.to_lowercase();
        let global = COMMANDS
            .iter()
            .filter(|(id, _, _)| self.command_available(id))
            .map(|&(cmd, _, desc)| {
                let key = self.config.settings.key(cmd);
                let label = if key == ' ' {
                    "Space".into()
                } else {
                    key.to_string()
                };
                (Command::Workspace(cmd), format!("{label:<7} {desc}"))
            });
        let rules = self
            .presets()
            .iter()
            .enumerate()
            .map(|(i, (desc, _))| (Command::Preset(i, desc), format!("Select  {desc}")));
        let tools = Tool::all()
            .iter()
            .map(|&tool| (Command::Switch(tool), format!("Tool    {}", tool.label())));
        let ops = OPERATIONS
            .iter()
            .filter(|(op, _, _)| self.config.current.tool.operations().contains(op))
            .map(|&(op, id, desc)| (Command::Operation(op, id), format!("Review  {desc}")));
        let mut entries: Vec<_> = global
            .chain(rules)
            .chain([(Command::Custom, "Select  Custom Select / Unselect".into())])
            .chain(ops)
            .chain(tools)
            .filter(|(cmd, desc)| {
                cmd.name().contains(&needle) || desc.to_lowercase().contains(&needle)
            })
            .collect();
        if !needle.is_empty() {
            entries.sort_by_key(|(cmd, _)| cmd.name().to_lowercase() != needle);
        }
        entries
    }
    fn panel_help(&self) -> Vec<String> {
        let prefix = match self.panels[self.panels.len() - 2].page {
            Page::Settings => "setup_",
            Page::Profiles => "profile_",
            Page::Rules | Page::Custom => "selection_",
            Page::Transfer => "transfer_",
            _ => unreachable!(),
        };
        let mut lines: Vec<_> = config::PANEL_KEYS
            .iter()
            .filter(|(id, _, _)| id.starts_with(prefix) && self.command_available(id))
            .map(|(id, _, desc)| format!("{}  {desc}", self.config.settings.key(id)))
            .collect();
        lines.push("↑↓ / jk navigate · Enter activate · Esc back".into());
        lines
    }
    // IDs are shared by rendering, help and editing. A hidden setting must
    // never receive a keystroke meant for another row.
    fn options(&self) -> &'static [usize] {
        match self.config.current.tool {
            Tool::Hash => &[
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
            ],
            Tool::Sampled => &[0, 1, 2, 3, 5, 6, 7, 8, 9, 11, 13, 14, 15, 16, 17, 18, 19],
            Tool::Name => &[0, 1, 2, 3, 5, 6, 7, 8, 25, 26, 13, 14, 18, 19],
            Tool::Size => &[0, 1, 2, 3, 5, 6, 7, 8, 13, 14, 18, 19],
            Tool::EmptyFiles => &[0, 1, 5, 6, 7, 23, 24, 18, 19],
            Tool::BigFiles => &[0, 1, 5, 6, 7, 20, 21, 18, 19],
            Tool::Temporary => &[0, 1, 7, 22, 18, 19],
            Tool::EmptyFolders => &[1, 7, 19],
            Tool::InvalidSymlinks => &[0, 1, 5, 6, 7, 19],
            Tool::BrokenFiles => &[0, 1, 2, 3, 5, 6, 7, 27, 28, 29, 30, 31, 32, 33, 34, 18, 19],
            Tool::BadExtensions => &[0, 1, 2, 3, 5, 6, 7, 35, 18, 19],
            Tool::SimilarImages => &[
                0, 1, 2, 3, 5, 6, 7, 8, 9, 13, 43, 44, 45, 46, 47, 48, 49, 18, 19,
            ],
            Tool::SimilarVideos => &[
                0, 1, 2, 3, 5, 6, 7, 8, 9, 13, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62,
                63, 64, 65, 66, 18, 19,
            ],
            Tool::SameMusic => &[
                0, 1, 2, 3, 5, 6, 7, 8, 9, 13, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 19,
            ],
            Tool::ExifRemoval => &[0, 1, 2, 3, 5, 6, 7, 94, 93, 18, 19],
            Tool::VideoOptimizer if self.config.current.optimize.mode == 0 => &[
                0, 1, 2, 3, 5, 6, 7, 78, 95, 79, 80, 81, 97, 82, 83, 84, 85, 86, 87, 92, 18, 19,
            ],
            Tool::VideoOptimizer if self.config.current.optimize.crop_auto => &[
                0, 1, 2, 3, 5, 6, 7, 78, 88, 89, 90, 91, 96, 82, 83, 84, 85, 86, 87, 92, 18, 19,
            ],
            Tool::VideoOptimizer => &[
                0, 1, 2, 3, 5, 6, 7, 78, 88, 89, 90, 91, 96, 79, 80, 81, 82, 83, 84, 85, 86, 87,
                92, 18, 19,
            ],
            Tool::BadNames => &[0, 1, 2, 3, 5, 6, 7, 36, 37, 38, 39, 40, 41, 42, 18, 19],
        }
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
                    format!("{:?}", p.algorithm),
                    p.extensions.join(","),
                    p.exclude_extensions.join(","),
                    p.exclude_patterns.join(","),
                    check(p.aliases).into(),
                    check(p.cache).into(),
                    check(p.prehash).into(),
                    p.cache_min.to_string(),
                    p.prehash_min.to_string(),
                    p.preferred.as_deref().map(show).unwrap_or_default(),
                    check(self.config.strict()).into(),
                    check(p.tool == Tool::Sampled).into(),
                    p.sample.blocks.to_string(),
                    p.sample.block_bytes.to_string(),
                    self.config.settings.protocol.clone(),
                    String::new(),
                    p.filesystem.limit.to_string(),
                    check(p.filesystem.smallest).into(),
                    p.filesystem.suffixes.join(","),
                    check(p.filesystem.nulls).into(),
                    check(p.filesystem.non_graphic).into(),
                    check(p.case_sensitive_names).into(),
                    check(p.match_size_with_name).into(),
                    check(p.inspection.pdf).into(),
                    check(p.inspection.audio).into(),
                    check(p.inspection.image).into(),
                    check(p.inspection.archive).into(),
                    check(p.inspection.font).into(),
                    check(p.inspection.markup).into(),
                    check(p.inspection.video_probe).into(),
                    check(p.inspection.video_decode).into(),
                    check(p.inspection.no_extension).into(),
                    check(p.inspection.lower_extension).into(),
                    check(p.inspection.emoji).into(),
                    check(p.inspection.trim).into(),
                    check(p.inspection.ascii).into(),
                    check(p.inspection.restrict).into(),
                    p.inspection.allowed.clone(),
                    check(p.inspection.repeated).into(),
                    [
                        "Gradient",
                        "Mean",
                        "Blockhash",
                        "VertGradient",
                        "DoubleGradient",
                        "Median",
                    ][p.image.algorithm]
                        .into(),
                    ["Lanczos3", "Nearest", "Triangle", "Gaussian", "CatmullRom"][p.image.filter]
                        .into(),
                    ["8", "16", "32", "64"][p.image.size].into(),
                    p.image.difference.to_string(),
                    ["Off", "MirrorFlip", "MirrorFlipRotate90"][p.image.geometry].into(),
                    check(p.image.exclude_size).into(),
                    check(p.image.exclude_resolution).into(),
                    check(p.video.audio).into(),
                    p.video.tolerance.to_string(),
                    p.video.skip.to_string(),
                    p.video.seconds.to_string(),
                    p.video.windows.to_string(),
                    check(p.video.crop).into(),
                    p.video.duration_pct.to_string(),
                    p.video.window_pct.to_string(),
                    p.video.subclip_pct.to_string(),
                    check(p.video.exclude_size).into(),
                    check(p.video.exclude_resolution).into(),
                    p.video.coverage.to_string(),
                    p.video.ratio.to_string(),
                    p.video.minimum.to_string(),
                    p.video.difference.to_string(),
                    p.video.tiles.to_string(),
                    p.video.percent.to_string(),
                    check(p.music.audio).into(),
                    check(p.music.title).into(),
                    check(p.music.artist).into(),
                    check(p.music.year).into(),
                    check(p.music.length).into(),
                    check(p.music.genre).into(),
                    check(p.music.bitrate).into(),
                    check(p.music.approximate).into(),
                    check(p.music.similar_titles).into(),
                    p.music.segment.to_string(),
                    p.music.difference.to_string(),
                    ["Transcode", "Black bars", "Static content"][p.optimize.mode].into(),
                    ["H264", "H265", "AV1", "VP9"][p.optimize.codec].into(),
                    ["Software", "NVENC", "VAAPI", "QSV", "VideoToolbox", "AMF"]
                        [p.optimize.encoder]
                        .into(),
                    p.optimize.quality.to_string(),
                    check(p.optimize.smaller).into(),
                    check(p.optimize.resize).into(),
                    p.optimize.width.to_string(),
                    p.optimize.height.to_string(),
                    check(p.optimize.denoise).into(),
                    p.optimize.strength.to_string(),
                    p.optimize.threshold.to_string(),
                    p.optimize.coverage.to_string(),
                    p.optimize.samples.to_string(),
                    p.optimize.minimum.to_string(),
                    check(p.optimize.replace).into(),
                    check(p.exif.replace).into(),
                    clean(&p.ignored_tags.join(",")),
                    clean(&p.excluded_codecs.join(",")),
                    check(p.optimize.crop_auto).into(),
                    if p.optimize.encoder == 0 {
                        p.optimize.template()
                    } else {
                        "Software only".into()
                    },
                ];
                lines.extend(self.options().iter().map(|&i| match i {
                    9 if p.tool.media() => format!("{:<25} {}", "Core media cache", vals[i]),
                    19 => "Start scan".into(),
                    _ => format!("{:<25} {}", OPTIONS[i], vals[i]),
                }));
                lines
            }
            Page::Profiles => std::iter::once("+ Save current setup as…".into())
                .chain(self.config.settings.profiles.iter().map(|(name, profile)| {
                    format!(
                        "{name} · {}",
                        if profile.tool.metadata_match() {
                            profile.evidence().label()
                        } else {
                            profile.tool.label().into()
                        }
                    )
                }))
                .collect(),
            Page::Rules => self
                .presets()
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
            Page::Actions => p
                .tool
                .operations()
                .iter()
                .map(|op| op.label().to_string())
                .collect(),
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
            Page::PanelHelp => self.panel_help(),
            Page::Help | Page::Palette => self
                .palette_entries()
                .into_iter()
                .map(|(_, label)| label)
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
                            self.table.data.evidence.label(),
                            self.table.data.groups[self.table.row().unwrap().0].key
                        ),
                        self.table
                            .data
                            .details
                            .get(&f.path)
                            .cloned()
                            .unwrap_or_default(),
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
            Page::Report | Page::Review | Page::Preflight => vec![],
        }
    }
    fn count(&self) -> usize {
        match self.page() {
            Some(Page::Review) => self.plan.as_ref().unwrap().lines.len(),
            Some(Page::Report) => self.report.len(),
            Some(Page::Preflight) => self.preflight.as_ref().unwrap().lines.len(),
            Some(Page::Browser) => self.browser.as_ref().unwrap().dirs.len() + 2,
            _ => self.items().len(),
        }
    }
}
