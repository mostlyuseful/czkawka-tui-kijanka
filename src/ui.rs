use crate::{
    app::{App, Focus, Full, Page, ROLES},
    table::{FILES, GROUPS, Row},
};
use kijanka::{model::*, preview::Preview};
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph, Wrap},
};
use std::path::Path;

const ACCENT: Color = Color::Cyan;
const WARM: Color = Color::Yellow;
const DIM: Color = Color::DarkGray;
fn block(title: impl Into<String>, focus: bool) -> Block<'static> {
    Block::bordered()
        .border_style(if focus { ACCENT } else { DIM })
        .title(format!(" {} ", title.into()).bold())
}
fn highlight(on: bool) -> Style {
    if on {
        Style::default().bg(Color::Cyan).fg(Color::Black).bold()
    } else {
        Style::default()
    }
}
fn line(f: &mut Frame, r: Rect, s: impl Into<String>, style: impl Into<Style>) {
    f.render_widget(Paragraph::new(s.into()).style(style), r);
}
fn at(area: Rect, n: usize) -> Rect {
    Rect::new(area.x, area.y + n as u16, area.width, 1)
}
pub fn time(m: &Member) -> String {
    chrono::DateTime::from_timestamp(m.stamp.mtime.0, 0)
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
fn clip(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        text.into()
    } else {
        format!(
            "{}…",
            text.chars()
                .take(width.saturating_sub(1))
                .collect::<String>()
        )
    }
}
fn tail(text: &str, width: usize) -> String {
    let n = text.chars().count();
    if n <= width {
        return text.into();
    }
    format!(
        "…{}",
        text.chars()
            .skip(n - width.saturating_sub(1))
            .collect::<String>()
    )
}
fn table(f: &mut Frame, app: &mut App, r: Rect) {
    let t = &mut app.table;
    let q = &t.query;
    let grouped = app.config.current.tool.grouped();
    let title = if !grouped {
        format!(
            "{} item{} · {}{}",
            t.data.groups.len(),
            if t.data.groups.len() == 1 { "" } else { "s" },
            ["scan order", "name", "path", "modified", "size"][q.files],
            if q.filter.is_empty() {
                String::new()
            } else {
                format!(" · /{}", clean(&q.filter))
            }
        )
    } else {
        format!(
            "{} group{} · {} / {}{}{}",
            t.data.groups.len(),
            if t.data.groups.len() == 1 { "" } else { "s" },
            GROUPS[q.groups],
            FILES[q.files],
            if q.aliases { " · aliases" } else { "" },
            if q.filter.is_empty() {
                String::new()
            } else {
                format!(" · /{}", clean(&q.filter))
            }
        )
    };
    let b = block(title, app.focus == Focus::Results || app.full.is_some());
    let inner = b.inner(r);
    f.render_widget(b, r);
    if inner.is_empty() {
        return;
    }
    let capacity = inner.height as usize;
    app.page_size = capacity;
    if t.rows.is_empty() {
        let msg = if t.data.groups.is_empty() {
            format!(
                "\n  No results to review\n\n  {}  Directories and scan options\n  {}  Start scan\n  {}  Find a command",
                app.config.settings.key("settings"),
                app.config.settings.key("scan"),
                app.config.settings.key("palette")
            )
        } else {
            "\n  No matches · Esc clears the filter".into()
        };
        f.render_widget(Paragraph::new(msg), inner);
        return;
    }
    t.offset = t
        .offset
        .min(t.cursor)
        .max((t.cursor + 1).saturating_sub(capacity))
        .min(t.rows.len().saturating_sub(capacity));
    for (n, &Row(g, i)) in t.rows.iter().skip(t.offset).take(capacity).enumerate() {
        let group = &t.data.groups[g];
        let active = t.offset + n == t.cursor;
        let rect = at(inner, n);
        if let Some(i) = i {
            let file = &group.files[i];
            let p = &file.path;
            let flag = if t.selection.marked.contains(p) {
                "[x]"
            } else if file.reference {
                "REF"
            } else {
                "[ ]"
            };
            let keeper = if t.selection.keepers.get(&g) == Some(p) {
                "K"
            } else {
                " "
            };
            let links = if file.stamp.links > 1 {
                format!("×{}", file.stamp.links)
            } else {
                String::new()
            };
            let name = show(Path::new(p.file_name().unwrap_or_default()));
            let dir = show(p.parent().unwrap_or(p));
            let style = if active {
                highlight(true)
            } else if file.reference {
                Style::default().fg(WARM)
            } else if flag == "[x]" {
                Style::default().fg(Color::Green)
            } else {
                Style::default()
            };
            if let Some(info) = t.data.details.get(p) {
                let w = (inner.width as usize / 4).clamp(10, 36);
                line(
                    f,
                    rect,
                    format!(
                        " {flag} {keeper} {:w$} {:>10}  {info}",
                        clip(&name, w),
                        bytes(file.stamp.size)
                    ),
                    style,
                );
                continue;
            }
            if !grouped {
                let w = (inner.width as usize / 3).clamp(10, 48);
                line(
                    f,
                    rect,
                    format!(
                        " {flag} {:w$} {:>10}  {}  {dir}",
                        clip(&name, w),
                        bytes(file.stamp.size),
                        clean(&group.key)
                    ),
                    style,
                );
                continue;
            }
            let w = (inner.width as usize / 4).clamp(10, 36);
            let name = clip(&name, w);
            let details = if inner.width >= 72 {
                format!("{:>10}  {}  ", bytes(file.stamp.size), time(file))
            } else {
                String::new()
            };
            let prefix = format!(" {flag} {keeper} {name:w$} {links:3} {details}");
            let dir = tail(
                &dir,
                (inner.width as usize).saturating_sub(Line::from(prefix.as_str()).width()),
            );
            line(f, rect, format!("{prefix}{dir}"), style);
        } else {
            let arrow = if t.folded.contains(&g) { "▸" } else { "▾" };
            let text = if t.data.evidence.tool().media() {
                format!(
                    "{arrow} #{}  SIMILAR · {} · {}",
                    g + 1,
                    t.index.counts[g],
                    group.key
                )
            } else if t.data.evidence.tool().metadata_match() {
                format!(
                    "{arrow} #{}  {} candidates · UNVERIFIED · {}",
                    g + 1,
                    t.index.counts[g],
                    group.key
                )
            } else {
                format!(
                    "{arrow} #{}  {} copies · {} each · ~{}",
                    g + 1,
                    t.index.counts[g],
                    bytes(group.files[0].stamp.size),
                    bytes(t.index.potential[g])
                )
            };
            line(
                f,
                rect,
                text,
                if active {
                    highlight(true)
                } else {
                    Style::default().fg(ACCENT).bold()
                },
            );
        }
    }
}
fn draw_preview(f: &mut Frame, app: &App, preview: &mut Preview, area: Rect, full: bool) {
    let t = &app.table;
    if full
        && let Evidence::Images(_) = t.data.evidence
        && let Some(Row(g, Some(i))) = t.row()
    {
        let files = &t.data.groups[g].files;
        let current = &files[i];
        if let Some(peer) = files
            .iter()
            .filter(|p| p.stamp.id != current.stamp.id)
            .min_by_key(|p| {
                (
                    t.selection.keepers.get(&g) != Some(&p.path),
                    !p.reference,
                    &p.path,
                )
            })
        {
            preview.compare(f, area, current, peer);
            return;
        }
    }
    if matches!(t.data.evidence, Evidence::Optimize(_)) {
        preview.draw_kind(
            f,
            area,
            t.member(),
            kijanka::preview::PreviewKind::Video {
                tiles: 4,
                percent: 10,
            },
        );
    } else if let Evidence::Videos(s) = t.data.evidence {
        preview.draw_kind(
            f,
            area,
            t.member(),
            kijanka::preview::PreviewKind::Video {
                tiles: s.tiles as u8,
                percent: s.percent as u8,
            },
        );
    } else {
        preview.draw(f, area, t.member());
    }
}

fn workspace(f: &mut Frame, app: &mut App, preview: &mut Preview, area: Rect) {
    if app.full == Some(Full::Preview) {
        draw_preview(f, app, preview, area, true);
        return;
    }
    if app.full == Some(Full::Results) {
        preview.hide();
        table(f, app, area);
        return;
    }
    let [roots, body] = Layout::vertical([Constraint::Length(3), Constraint::Min(1)]).areas(area);
    let per_root = (area.width as usize - 2) / app.roots().count().clamp(1, 3);
    let paths = app
        .roots()
        .map(|(r, _, p)| {
            format!(
                "{} {}",
                ROLES[r],
                tail(&show(p), per_root.saturating_sub(ROLES[r].len() + 4))
            )
        })
        .collect::<Vec<_>>()
        .join("   ");
    let label = format!(
        "Next scan · {}{}{}",
        app.config.current.evidence().label(),
        if app.config.transient {
            " · CLI overrides"
        } else {
            ""
        },
        if app.config.current.tool.grouped() && app.config.strict() {
            " · strict"
        } else {
            ""
        }
    );
    f.render_widget(Paragraph::new(paths).block(block(label, false)), roots);
    let tools =
        app.sidebar && (area.width >= 110 || app.focus == Focus::Tools || app.force_sidebar);
    let image = app.command_available("preview")
        && app.preview
        && (area.width >= 100 || app.focus == Focus::Preview || app.force_preview);
    let [side, list, pane] = Layout::horizontal([
        Constraint::Length(if tools { 21 } else { 0 }),
        Constraint::Min(24),
        Constraint::Percentage(if image { 33 } else { 0 }),
    ])
    .areas(body);
    if tools {
        let b = block("Tools", app.focus == Focus::Tools);
        let inner = b.inner(side);
        f.render_widget(b, side);
        let capacity = inner.height as usize;
        let start = (app.tool_cursor + 1).saturating_sub(capacity);
        for (n, tool) in Tool::all().iter().skip(start).take(capacity).enumerate() {
            let active = *tool == app.config.current.tool;
            line(
                f,
                at(inner, n),
                format!("{} {}", if active { "›" } else { " " }, tool.label()),
                highlight(app.focus == Focus::Tools && start + n == app.tool_cursor),
            );
        }
    }
    table(f, app, list);
    if image {
        draw_preview(f, app, preview, pane, false);
    } else {
        preview.hide();
    }
}
fn panel(f: &mut Frame, app: &mut App, area: Rect) -> String {
    let panel = app.panel().unwrap();
    let pos = panel.pos;
    let page = panel.page;
    let key = |id| app.config.settings.key(id);
    let contextual;
    let (title, hint) = match page {
        Page::Settings => ("Scan setup · exclude > reference > include", {
            contextual = format!(
                "Enter edit · {} browse · {} role · {} remove · {} scan · {} help · Esc",
                key("setup_browse"),
                key("setup_role"),
                key("setup_remove"),
                key("setup_scan"),
                key("help")
            );
            contextual.as_str()
        }),
        Page::Profiles => ("Profiles", {
            contextual = format!(
                "Enter load · {} new · {} overwrite · {} rename · {} delete · {} help · Esc",
                key("profile_new"),
                key("profile_overwrite"),
                key("profile_rename"),
                key("profile_delete"),
                key("help")
            );
            contextual.as_str()
        }),
        Page::Rules if !app.config.current.tool.grouped() => {
            ("Selection", "Enter apply / configure · Esc cancel")
        }
        Page::Custom if !app.config.current.tool.grouped() => {
            contextual = format!(
                "Space enable · Enter edit · {} apply · Esc cancel",
                key("selection_apply")
            );
            ("Custom · KB & local time", contextual.as_str())
        }
        Page::Rules | Page::Custom if !app.command_available("selection_override") => {
            contextual = format!(
                "Enter open/edit · Space toggle · {} scope · {} apply · Esc",
                key("selection_scope"),
                key("selection_apply")
            );
            ("Selection · keep one required", contextual.as_str())
        }
        Page::Rules => ("Bulk selection · keep = mark all but one", {
            contextual = format!(
                "Enter apply/open · {} scope · {} keep-one · {} help · Esc",
                key("selection_scope"),
                key("selection_override"),
                key("help")
            );
            contextual.as_str()
        }),
        Page::Custom => (
            "Custom · AND · = < <= > >= · DD-MM-YYYY or YYYY-MM-DD [HH:MM:SS]",
            {
                contextual = format!(
                    "Enter edit · Space toggle · {} scope · {} keep-one · {} apply · {} help · Esc",
                    key("selection_scope"),
                    key("selection_override"),
                    key("selection_apply"),
                    key("help")
                );
                contextual.as_str()
            },
        ),
        Page::Browser => (
            "Choose directory",
            "Enter open/use · Space choose highlighted · Esc back",
        ),
        Page::Actions => (
            "Operations on ALL marked paths",
            if app.config.current.tool.grouped() {
                "Enter plan · Esc back · Set keeper on an unmarked result first"
            } else {
                "Enter plan · Esc back"
            },
        ),
        Page::Transfer => ("Move / copy", {
            contextual = format!(
                "Enter edit · Space toggle · {} browse · {} help · Esc back",
                key("transfer_browse"),
                key("help")
            );
            contextual.as_str()
        }),
        Page::PanelHelp => ("Panel shortcuts", "Esc back"),
        Page::Help => (
            "Commands · arrows/hjkl · Tab panes · Enter fold · tmux survives SSH loss",
            "Enter run · PgUp/PgDn scroll · Esc back",
        ),
        Page::Palette => (
            "Find a command",
            "Type to search · ↑↓ choose · Enter run · Esc back",
        ),
        Page::Preflight => (
            "Scan preflight · effective roots",
            "Enter start · Esc back · ↑↓ scroll · ←→ horizontal",
        ),
        Page::Report => ("Report", "↑↓ or PgUp/PgDn · ←→ horizontal · Esc close"),
        Page::Details => ("File details", "←→ horizontal · Esc close"),
        Page::Review => (
            "Review file operations · check all pages",
            if app.plan.as_ref().unwrap().requires_media_consent() {
                "Y continue to unique-file warning · Esc cancel · arrows scroll"
            } else if app.plan.as_ref().unwrap().requires_sample_consent() {
                "Y continue to risk warning · Esc cancel · arrows scroll"
            } else if app.plan.as_ref().unwrap().requires_reference_consent() {
                "Y continue to reference warning · Esc cancel · arrows scroll"
            } else {
                "Y execute · Esc cancel · ↑↓ scroll · ←→ horizontal"
            },
        ),
        Page::Confirm => (
            "Confirm",
            if app.confirmation_key() == 'L' {
                "L allow reference links for this plan only · any other key cancels"
            } else if app.confirmation_key() == 'U' {
                "U accept unique-file risk · any other key cancels"
            } else if app.confirmation_key() == 'R' {
                "R accept sampled-only verification · any other key cancels"
            } else if app.confirmation_key() == 'A' {
                "A remove all originals · any other key cancels"
            } else {
                "Y confirm · any other key cancels"
            },
        ),
    };
    let rule = matches!(page, Page::Rules | Page::Custom);
    let header = if page == Page::Palette {
        format!("{title} : {}▏", clean(&app.palette))
    } else if rule {
        format!(
            "{title} · {}",
            app.scope
                .map_or("filtered".into(), |g| format!("#{}", g + 1))
        )
    } else {
        title.into()
    };
    let area = if page == Page::Settings && area.height >= 8 {
        let layout = if area.width >= 110 {
            Layout::horizontal([Constraint::Min(60), Constraint::Length(46)])
        } else {
            Layout::vertical([Constraint::Min(3), Constraint::Length(6)])
        };
        let [list, help] = layout.areas(area);
        let (title, text) = app.setting_help();
        f.render_widget(
            Paragraph::new(text)
                .wrap(Wrap { trim: true })
                .block(block(format!("Help · {title}"), false)),
            help,
        );
        list
    } else {
        area
    };
    let b = block(header, true);
    let r = b.inner(area);
    f.render_widget(b, area);
    let [body, summary] = Layout::vertical([
        Constraint::Min(1),
        Constraint::Length(if rule { 2 } else { 0 }),
    ])
    .areas(r);
    let capacity = body.height as usize;
    app.page_size = capacity.max(1);
    let items;
    let lines = match page {
        Page::Review => &app.plan.as_ref().unwrap().lines,
        Page::Report => &app.report,
        Page::Preflight => &app.preflight.as_ref().unwrap().lines,
        _ => {
            items = app.items();
            &items
        }
    };
    let start = pos
        .saturating_sub(capacity / 2)
        .min(lines.len().saturating_sub(capacity));
    if lines.is_empty() {
        line(f, body, "Nothing to show", DIM);
    }
    for (n, s) in lines.iter().skip(start).take(capacity).enumerate() {
        let style = if page == Page::Confirm {
            Style::default().fg(WARM).bold()
        } else if n + start == pos {
            highlight(true)
        } else if s.starts_with("SKIP") || s.starts_with("FAILED") {
            Style::default().fg(WARM)
        } else {
            Style::default()
        };
        f.render_widget(
            Paragraph::new(clean(s))
                .scroll((0, panel.horizontal))
                .style(style),
            at(body, n),
        );
    }
    if rule {
        let msg = match &app.draft {
            Some(Ok(d)) => d.summary.clone(),
            Some(Err(e)) => clean(&format!("{e:#}")),
            None if page == Page::Rules && pos == app.presets().len() => {
                "Enter to configure custom expressions".into()
            }
            None => "Calculating…".into(),
        };
        f.render_widget(
            Paragraph::new(format!(
                "{} · {}\n{msg}",
                if !app.config.current.tool.grouped() {
                    "Individual items"
                } else if app.protect {
                    "Keep one ON"
                } else {
                    "WARNING: can mark ALL copies"
                },
                app.scope.map_or(
                    if app.config.current.tool.grouped() {
                        "All matching groups"
                    } else {
                        "Filtered paths"
                    }
                    .into(),
                    |g| format!("Group {} only", g + 1)
                )
            ))
            .fg(WARM),
            summary,
        );
    }
    format!(
        "{}/{}  {hint}",
        if lines.is_empty() { 0 } else { pos + 1 },
        lines.len()
    )
}

pub fn render(f: &mut Frame, app: &mut App, preview: &mut Preview) {
    let area = f.area();
    app.width = area.width;
    app.too_small = area.width < 36 || area.height < 10;
    if app.too_small {
        preview.hide();
        f.render_widget(
            Paragraph::new("Enlarge terminal (80×24 recommended)").wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let [head, content, status, prompt, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(area);
    let t = &app.table;
    let s = &t.selection;
    line(
        f,
        head,
        format!(
            " KIJANKA  /  {}   {} marked · {} hidden · {} · {}",
            app.config.current.tool.label(),
            s.marked.len(),
            t.hidden,
            bytes(s.logical),
            if t.data.evidence.replacement().is_some() {
                "output size unknown".into()
            } else {
                format!("est. {}", bytes(s.savings))
            }
        ),
        Style::default().bg(ACCENT).fg(Color::Black).bold(),
    );
    let mut hints = if app.page().is_some() {
        preview.hide();
        panel(f, app, content)
    } else {
        workspace(f, app, preview, content);
        let cfg = &app.config.settings;
        format!(
            "{} scan  {} setup  {} mark  {} rules  {} actions  {}  {} help  {} quit",
            cfg.key("scan"),
            cfg.key("settings"),
            if cfg.key("mark") == ' ' {
                "Space".into()
            } else {
                cfg.key("mark").to_string()
            },
            cfg.key("select"),
            cfg.key("actions"),
            if app.command_available("preview") {
                format!("{} preview", cfg.key("preview"))
            } else {
                format!("{} details", cfg.key("details"))
            },
            cfg.key("help"),
            cfg.key("quit")
        )
    };
    if let Some(p) = app.progress() {
        if app.saving() {
            line(f, status, p, WARM);
        } else {
            line(f, status, format!("^C stop · {p}"), WARM);
        }
    } else if app.waiting() {
        line(f, status, "Updating view…", WARM);
    } else if !app.note.is_empty() {
        line(f, status, clean(&app.note), WARM);
    } else if let Some(m) = app.table.member() {
        line(
            f,
            status,
            tail(&show(&m.path), status.width as usize),
            ACCENT,
        );
    }
    if let Some(e) = &app.editor {
        let value = format!(
            "{}▏{}",
            clean(&e.value[..e.cursor]),
            clean(&e.value[e.cursor..])
        );
        let label = e.field.label();
        let scroll = Line::from(clean(&e.value[..e.cursor]))
            .width()
            .saturating_sub((prompt.width as usize).saturating_sub(label.len() + 5));
        let [left, right] = Layout::horizontal([
            Constraint::Length((label.len() + 2) as u16),
            Constraint::Min(1),
        ])
        .areas(prompt);
        line(f, left, format!("{label}:"), WARM);
        f.render_widget(
            Paragraph::new(value).scroll((0, scroll.min(65535) as u16)),
            right,
        );
        hints = if e.field.path() {
            "Tab complete · Enter accept · Esc cancel"
        } else {
            "Enter accept · Esc cancel"
        }
        .into();
    } else if app.page() == Some(Page::Review) {
        let plan = app.plan.as_ref().unwrap();
        line(
            f,
            prompt,
            if plan.all_copies {
                "WARNING: all copies in at least one group"
            } else {
                &plan.lines[0]
            },
            WARM,
        );
    } else if app.page().is_none() {
        line(
            f,
            prompt,
            format!(
                "{} filter · {} · {} details · {} palette · {} report · Tab tools",
                app.config.settings.key("filter"),
                if app.config.current.tool.grouped() {
                    format!("{} keeper", app.config.settings.key("keeper"))
                } else {
                    format!("{} sort", app.config.settings.key("files"))
                },
                app.config.settings.key("details"),
                app.config.settings.key("palette"),
                app.config.settings.key("report")
            ),
            DIM,
        );
    }
    line(f, footer, hints, Style::default().fg(ACCENT).bold());
}
