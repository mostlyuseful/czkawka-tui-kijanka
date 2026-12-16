use super::*;
use crate::config::Cli;
use clap::Parser;
use kijanka::preview::Preview;
use ratatui::{Terminal, backend::TestBackend};

fn setup(path: &Path) -> App {
    let args = Cli::parse_from(["kijanka"]);
    App::new(
        Config::open(&args, path.join("config.toml")).unwrap(),
        false,
    )
}
fn send(app: &mut App, key: Key) {
    app.key(KeyEvent::new(key, KeyModifiers::NONE));
}
fn press(app: &mut App, keys: &str) {
    for c in keys.chars() {
        send(
            app,
            match c {
                '\n' => Key::Enter,
                '\x1b' => Key::Esc,
                '\t' => Key::Tab,
                _ => Key::Char(c),
            },
        )
    }
}
fn wait(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(8);
    while app.job.is_some() || app.waiting() || app.suggest_at.is_some() || app.suggestion.is_some()
    {
        app.tick();
        assert!(Instant::now() < deadline, "job timed out: {}", app.note);
        thread::yield_now();
        thread::sleep(Duration::from_millis(5));
    }
}
fn screen(app: &mut App, w: u16, h: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    let mut preview = Preview::new("text");
    terminal
        .draw(|frame| crate::ui::render(frame, app, &mut preview))
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}
fn interactive_scan(a: &mut App) {
    press(a, "s");
    wait(a);
    assert_eq!(a.page(), Some(Page::Preflight), "{}", a.note);
    send(a, Key::Enter);
    wait(a);
}
fn scanned(path: &Path) -> App {
    let mut a = setup(path);
    let data = path.join("data");
    fs::create_dir(&data).unwrap();
    for name in ["a.jpg", "b.jpg", "c.jpg"] {
        fs::write(data.join(name), b"same").unwrap();
    }
    a.config.current.cache = false;
    a.config.current.include.push(data);
    interactive_scan(&mut a);
    assert_eq!(a.table.rows.len(), 4, "{}", a.note);
    for phase in [
        "Core scan:",
        "Metadata:",
        "Group ordering:",
        "Table:",
        "Total:",
    ] {
        assert!(
            a.report.iter().any(|line| line.starts_with(phase)),
            "{:?}",
            a.report
        );
    }
    a
}
fn edit_option(a: &mut App, index: usize, input: &str) {
    send(a, Key::Home);
    for _ in 0..3 + index {
        send(a, Key::Down);
    }
    send(a, Key::Enter);
    let e = a.editor.as_ref().unwrap();
    assert_eq!(e.field, Field::Option(index));
    for _ in 0..e.value.len() {
        send(a, Key::Backspace);
    }
    press(a, input);
}

#[test]
fn byte_settings_accept_units_and_persist_integer_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    for (i, input) in [
        (2, "10K"),
        (3, "1.5G"),
        (11, "2mb"),
        (12, "0B"),
        (17, "512KiB"),
    ] {
        edit_option(&mut a, i, input);
        for width in [80, 120] {
            let frame = screen(&mut a, width, 24);
            assert!(
                frame.contains("Binary units"),
                "option {i} at {width}: {frame}"
            );
        }
        send(&mut a, Key::Enter);
        assert!(a.editor.is_none(), "{}", a.note);
    }
    a.config.persist().unwrap();
    let p = &setup(dir.path()).config.current;
    assert_eq!((p.min, p.max), (10240, 3 << 29));
    assert_eq!((p.cache_min, p.prehash_min), (2 << 20, 0));
    assert_eq!(p.sample.block_bytes, 512 << 10);
}

#[test]
fn invalid_units_and_out_of_range_edits_keep_original_settings() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    let original = a.config.current.clone();
    for (i, bad) in [
        (2, "0B"),
        (3, "0.1B"),
        (11, "8192P"),
        (12, "1X"),
        (16, "1K"),
        (17, "65M"),
    ] {
        edit_option(&mut a, i, bad);
        send(&mut a, Key::Enter);
        assert_eq!(a.editor.as_ref().unwrap().value, bad);
        assert!(!a.note.is_empty());
        assert_eq!(a.config.current, original);
        send(&mut a, Key::Esc);
    }
}

#[test]
fn modification_settings_and_template_survive_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    let open = |app: &mut App, label: &str| {
        let pos = app
            .items()
            .iter()
            .position(|v| v.starts_with(label))
            .unwrap();
        app.panels.last_mut().unwrap().pos = pos;
        send(app, Key::Enter);
    };
    a.switch_tool(Tool::ExifRemoval).unwrap();
    open(&mut a, "Keep EXIF tags");
    press(&mut a, "Make, Orientation\n");
    open(&mut a, "Replace original");
    assert!(a.config.current.exif.replace);
    a.switch_tool(Tool::VideoOptimizer).unwrap();
    assert!(!a.config.current.optimize.replace);
    open(&mut a, "FFmpeg template");
    assert!(a.editor.as_ref().unwrap().value.contains("-i {PATH}"));
    press(&mut a, " -preset fast\n");
    assert!(a.editor.is_none(), "{}", a.note);
    open(&mut a, "Mode");
    open(&mut a, "Crop: automatic codec");
    assert!(!a.items().iter().any(|v| v.starts_with("Output codec")));
    a.config.persist().unwrap();
    let p = &setup(dir.path()).config.current;
    assert_eq!(p.ignored_tags, ["Make", "Orientation"]);
    assert!(p.exif.replace && p.optimize.crop_auto && !p.optimize.replace);
    assert_eq!(p.optimize.mode, 1);
    assert_ne!(p.optimize.preset, 0);
}

#[test]
fn every_tool_setting_has_help_and_safe_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    for tool in Tool::all() {
        a.switch_tool(*tool).unwrap();
        let len = a.items().len();
        for row in 0..len {
            a.panels.last_mut().unwrap().pos = row;
            let (name, hint) = a.setting_help();
            assert!(!name.is_empty() && !hint.is_empty());
        }
    }
    a.switch_tool(Tool::SimilarVideos).unwrap();
    let pos = a
        .items()
        .iter()
        .position(|v| v.starts_with("Window count"))
        .unwrap();
    a.panels.last_mut().unwrap().pos = pos;
    press(&mut a, "\n");
    send(&mut a, Key::Backspace);
    press(&mut a, "21\n");
    assert!(a.note.contains("1..=20"), "{}", a.note);
    assert_eq!(a.config.current.video.windows, 5);
}

#[test]
fn filesystem_options_and_flat_review_use_only_applicable_rows() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    press(&mut a, ":big-files\n");
    let row = a
        .items()
        .iter()
        .position(|s| s.starts_with("File limit"))
        .unwrap();
    a.panels.last_mut().unwrap().pos = row;
    press(&mut a, "\n");
    assert_eq!(a.editor.as_ref().unwrap().field, Field::Option(20));
    send(&mut a, Key::Backspace);
    send(&mut a, Key::Backspace);
    press(&mut a, "2");
    press(&mut a, "\nj\n");
    assert!(a.config.current.filesystem.smallest);
    interactive_scan(&mut a);
    assert_eq!(a.table.rows.len(), 2);
    assert!(a.table.selection.keepers.is_empty());
    assert!(
        !a.palette_entries()
            .iter()
            .any(|(_, desc)| desc.contains("hardlink") || desc.contains("keeper"))
    );
    press(&mut a, ":select all\n");
    wait(&mut a);
    press(&mut a, "\n");
    assert_eq!(a.table.selection.marked.len(), 2);
    press(&mut a, "o");
    assert_eq!(a.items(), ["Trash", "Move / copy…", "PERMANENT DELETE"]);
}

#[test]
fn sidebar_and_palette_switch_tools_without_reusing_results() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    press(&mut a, " :sampled\n");
    assert!(a.note.contains("Clear marks"));
    assert_eq!(a.config.current.tool, Tool::Hash);
    assert_eq!(a.table.selection.marked.len(), 1);
    press(&mut a, " \t\tj\n");
    assert_eq!(a.config.current.tool, Tool::Sampled);
    assert_eq!(a.page(), Some(Page::Settings));
    assert!(!a.items().iter().any(|s| s.contains("Prehash")));
    assert!(a.table.rows.is_empty() && a.scanned_profile.is_none());
    assert!(a.report.is_empty());
    interactive_scan(&mut a);
    assert_eq!(
        a.table.data.evidence,
        Evidence::Sampled(Sampling::default())
    );
    press(&mut a, " d");
    wait(&mut a);
    assert!(a.plan.as_ref().unwrap().requires_sample_consent());
    press(&mut a, "\x1b /a.jpg\n:hash\n");
    wait(&mut a);
    assert_eq!(a.config.current.tool, Tool::Hash);
    assert!(a.table.rows.is_empty() && a.table.query.filter.is_empty());
    assert!(a.plan.is_none());
    interactive_scan(&mut a);
    assert_eq!(a.table.data.evidence, Evidence::Hash(Algorithm::Blake3));
    press(&mut a, " d");
    wait(&mut a);
    assert!(!a.plan.as_ref().unwrap().requires_sample_consent());
}

#[test]
fn sampled_profile_and_risk_prompt() {
    let d = tempfile::tempdir().unwrap();
    let mut a = scanned(d.path());
    press(&mut a, "c");
    send(&mut a, Key::End);
    press(&mut a, "kkkk ");
    assert_eq!(a.config.current.tool, Tool::Sampled);
    press(&mut a, "j\n");
    send(&mut a, Key::Backspace);
    send(&mut a, Key::Backspace);
    press(&mut a, "2\n");
    assert_eq!(a.config.current.sample.blocks, 2);
    press(&mut a, "\x1brnvideo\n");
    wait(&mut a);
    let args = Cli::parse_from(["kijanka", "--profile", "video"]);
    let config = Config::open(&args, d.path().join("config.toml")).unwrap();
    assert_eq!(config.current.tool, Tool::Sampled);
    assert_eq!(config.current.sample.blocks, 2);
    let args = Cli::parse_from(["kijanka", "other"]);
    assert_eq!(
        Config::open(&args, d.path().join("config.toml"))
            .unwrap()
            .current
            .tool,
        Tool::Hash
    );
    interactive_scan(&mut a);
    assert!(screen(&mut a, 80, 24).contains("SAMPLED"));
    press(&mut a, " o");
    send(&mut a, Key::End);
    press(&mut a, "\n");
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Review));
    press(&mut a, "Y");
    assert!(screen(&mut a, 80, 24).contains("lose unique files"));
    assert_eq!(a.confirmation_key(), 'R');
    press(&mut a, "Y");
    assert_eq!(a.page(), Some(Page::Review));
    let path = d.path().join("data/a.jpg");
    assert!(path.exists());
    press(&mut a, "YR");
    wait(&mut a);
    assert!(!path.exists(), "{:?}", a.report);
    assert!(d.path().join("data/b.jpg").exists());
}

#[test]
fn preflight_normalizes_before_traversal_and_preserves_marks_on_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    let root = dir.path().join("data");
    let protected = root.join("ref");
    let excluded = root.join("ignore");
    for path in [&protected, &excluded] {
        fs::create_dir(path).unwrap();
    }
    let alias = dir.path().join("alias");
    std::os::unix::fs::symlink(&root, &alias).unwrap();
    a.config
        .current
        .include
        .extend([alias, protected.clone(), excluded.clone()]);
    a.config.current.reference.push(protected.clone());
    a.config.current.exclude.push(excluded.clone());
    press(&mut a, " s");
    wait(&mut a);
    let frame = screen(&mut a, 120, 28);
    assert!(frame.contains("Scan preflight"));
    assert!(frame.contains("Resolved Include") && frame.contains("Redundant include"));
    assert!(frame.contains("Reference ") && frame.contains("Exclude "));
    assert!(frame.contains("Read-only inside include"));
    assert_eq!(a.table.selection.marked.len(), 1);
    send(&mut a, Key::Enter);
    assert_eq!(a.page(), Some(Page::Confirm));
    press(&mut a, "\x1b\x1b");
    assert_eq!(a.table.selection.marked.len(), 1);
    a.config.current.one_fs = true;
    press(&mut a, "s");
    wait(&mut a);
    let lines = &a.preflight.as_ref().unwrap().lines;
    for finding in [
        "Ignored include (reference)",
        "Ignored include (excluded)",
        "ALL starting roots",
    ] {
        assert!(lines.iter().any(|l| l.contains(finding)), "{lines:?}");
    }
    fs::rename(&root, dir.path().join("old")).unwrap();
    fs::create_dir_all(&protected).unwrap();
    fs::create_dir(&excluded).unwrap();
    press(&mut a, "\nY");
    wait(&mut a);
    assert!(a.note.contains("changed since preflight"), "{}", a.note);
    assert!(a.table.rows.is_empty());
}

#[test]
fn cli_auto_preflight_draws_effective_roots_then_starts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let mut initial = setup(dir.path());
    initial.config.current.cache = false;
    initial
        .config
        .current
        .include
        .push(dir.path().join("wrong"));
    initial.config.persist().unwrap();
    let data = dir.path().join("input");
    fs::create_dir(&data).unwrap();
    for file in ["a", "b"] {
        fs::write(data.join(file), b"same").unwrap();
    }
    let args = Cli::parse_from(["kijanka", "--scan", data.to_str().unwrap()]);
    let mut a = App::new(Config::open(&args, path).unwrap(), args.scan);
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Preflight));
    assert!(screen(&mut a, 120, 24).contains(data.to_str().unwrap()));
    assert!(a.after_draw());
    wait(&mut a);
    assert_eq!(a.table.rows.len(), 3);
    assert!(a.report.iter().any(|l| l.contains(data.to_str().unwrap())));
    assert!(!a.report.iter().any(|l| l.contains("wrong")));
}

#[test]
fn palette_opens_previews_and_review_without_confirming() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    a.config
        .settings
        .bindings
        .insert("selection_scope".into(), 'z');
    for (i, (label, _)) in PRESETS.iter().enumerate() {
        press(&mut a, &format!(":{label}\n"));
        assert_eq!(a.page(), Some(Page::Rules), "{label}");
        assert_eq!(a.pos(), i);
        assert!(a.table.selection.marked.is_empty());
        press(&mut a, "?");
        assert!(screen(&mut a, 80, 24).contains("z  Switch group"));
        press(&mut a, "\x1bg");
        assert!(a.scope.is_none());
        press(&mut a, "z");
        assert!(a.scope.is_some());
        send(&mut a, Key::Esc);
    }
    press(&mut a, ":custom\n");
    assert_eq!(a.page(), Some(Page::Custom));
    press(&mut a, "\x1b\x1b ");
    for cmd in ["copy", "move", "trash", "hardlink", "symlink", "delete"] {
        press(&mut a, &format!(":{cmd}\n"));
        wait(&mut a);
        if matches!(cmd, "move" | "copy") {
            assert_eq!(a.page(), Some(Page::Transfer));
            assert_eq!(a.transfer.copy, cmd == "copy");
        } else {
            assert_eq!(a.page(), Some(Page::Review), "{cmd}: {}", a.note);
            assert!(a.plan.is_some());
        }
        send(&mut a, Key::Esc);
        assert!(dir.path().join("data/a.jpg").is_file());
    }
}

#[test]
fn profile_commit_is_serialized_and_quit_drains_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    press(&mut a, "\x1brnfirst\n");
    assert!(a.saving() && a.config.settings.profiles.is_empty());
    assert!(screen(&mut a, 80, 24).contains("Saving profile"));
    press(&mut a, "r");
    assert!(a.page().is_none());
    press(&mut a, "?");
    assert_eq!(a.page(), Some(Page::Help));
    press(&mut a, "\x1bq");
    assert!(a.quitting && !a.done);
    wait(&mut a);
    assert!(
        a.done
            && setup(dir.path())
                .config
                .settings
                .profiles
                .contains_key("first")
    );
}

#[test]
fn failed_profile_write_does_not_publish_or_retry_on_quit() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = setup(dir.path());
    press(&mut a, "\x1brnfirst\n");
    wait(&mut a);
    let path = dir.path().join("config.toml");
    fs::write(&path, "# external change").unwrap();
    press(&mut a, "rjdYq");
    wait(&mut a);
    assert!(!a.done && !a.quitting);
    assert_eq!(a.page(), Some(Page::Report));
    assert!(a.report[0].contains("changed externally"));
    assert!(a.config.settings.profiles.contains_key("first"));
    assert_eq!(fs::read_to_string(path).unwrap(), "# external change");
}

#[test]
fn workspace_and_profiles() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path();
    let mut a = setup(path);
    let root = path.join("directory");
    fs::create_dir(&root).unwrap();
    assert!(screen(&mut a, 80, 24).contains("Scan setup"));
    press(&mut a, "\n");
    a.paste(path.join("direc").to_str().unwrap());
    send(&mut a, Key::Tab);
    wait(&mut a);
    press(&mut a, "\n");
    assert_eq!(a.config.current.include, [root]);
    press(&mut a, "jjjb");
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Browser));
    press(&mut a, "j ");
    assert_eq!(a.config.current.include, [path.to_path_buf()]);
    press(&mut a, "rrr");
    assert_eq!(a.config.current.include.len(), 1);
    press(&mut a, "\x1brnfirst\n");
    wait(&mut a);
    assert!(a.config.settings.profiles.contains_key("first"));
    press(&mut a, "rjrx\n");
    wait(&mut a);
    assert!(a.config.settings.profiles.contains_key("firstx"));
    press(&mut a, "rjd\n");
    assert!(a.config.settings.profiles.contains_key("firstx"));
    press(&mut a, "dY");
    wait(&mut a);
    assert!(a.config.settings.profiles.is_empty());
    let mut b = setup(path);
    assert_eq!(b.config.current.include, [path.to_path_buf()]);
    b.config.settings.bindings.insert("settings".into(), 'z');
    press(&mut b, "z");
    assert_eq!(b.page(), Some(Page::Settings));
    press(&mut b, "\x1b:direc\n");
    assert_eq!(b.page(), Some(Page::Settings));
}
#[test]
fn real_scan_filter_and_confirm() {
    let d = tempfile::tempdir().unwrap();
    let mut a = scanned(d.path());
    assert!(screen(&mut a, 80, 24).contains("3 copies"));
    press(&mut a, "p");
    assert!(screen(&mut a, 80, 24).contains("Preview"));
    press(&mut a, "f");
    assert!(!screen(&mut a, 124, 32).contains("Preview ·"));
    press(&mut a, "f");
    press(&mut a, "a");
    send(&mut a, Key::End);
    press(&mut a, "\nj\nb.*\n");
    wait(&mut a);
    assert_eq!(
        a.draft
            .as_ref()
            .unwrap()
            .as_ref()
            .unwrap()
            .selection
            .marked
            .len(),
        1
    );
    press(&mut a, "a/c.jpg\n");
    wait(&mut a);
    assert_eq!(a.table.hidden, 1);
    press(&mut a, "o");
    send(&mut a, Key::End);
    press(&mut a, "\n");
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Review));
    let review = screen(&mut a, 80, 24);
    assert!(
        review.contains("PERMANENT DELETE")
            && review.contains("HIDDEN")
            && review.contains("b.jpg")
    );
    press(&mut a, "\n");
    let file = d.path().join("data/b.jpg");
    assert!(file.exists());
    screen(&mut a, 15, 7);
    press(&mut a, "Y");
    assert!(a.job.is_none());
    screen(&mut a, 80, 24);
    a.reindex();
    press(&mut a, "Y");
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Report));
    // The c.jpg filter and surviving originals remain reviewable.
    assert_eq!(a.table.query.filter, "c.jpg");
    assert_eq!(a.table.rows.len(), 2);
    assert_eq!(a.table.data.groups[0].files.len(), 2);
    press(&mut a, "\x1b\x1b");
    wait(&mut a);
    assert_eq!(a.table.rows.len(), 3);
    assert!(a.table.selection.marked.is_empty());
    send(&mut a, Key::End);
    press(&mut a, " d");
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Review), "{}", a.note);
    assert!(!file.exists(), "{:?}", a.report);
    assert!(d.path().join("data/a.jpg").is_file());
}
#[test]
fn reconcile_partial_batch_keeps_only_trustworthy_groups() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    let root = dir.path().join("data");
    for name in ["x", "y", "z"] {
        fs::write(root.join(name), b"another").unwrap();
    }
    interactive_scan(&mut a);
    let g = a
        .table
        .data
        .groups
        .iter()
        .position(|g| g.files[0].stamp.size == 7)
        .unwrap();
    // The first group fails validation, the other loses one path. Confirm
    // keeper and fold state are remapped even if group indices shift.
    for path in ["a.jpg", "x"] {
        a.table.cursor = a
            .table
            .rows
            .iter()
            .position(|r| {
                r.1.is_some_and(|i| a.table.data.groups[r.0].files[i].path == root.join(path))
            })
            .unwrap();
        press(&mut a, " ");
    }
    Arc::make_mut(&mut a.table.selection)
        .keepers
        .insert(g, root.join("z"));
    a.table.fold(Some(true));
    press(&mut a, "o");
    send(&mut a, Key::End);
    send(&mut a, Key::Enter);
    wait(&mut a);
    fs::write(root.join("a.jpg"), b"edit").unwrap();
    press(&mut a, "Y");
    wait(&mut a);
    assert!(a.report.iter().any(|s| s.contains("uncertain state")));
    assert!(!root.join("x").exists());
    assert_eq!(fs::read(root.join("a.jpg")).unwrap(), b"edit");
    assert_eq!(a.table.data.groups.len(), 1);
    assert_eq!(a.table.selection.keepers[&0], root.join("z"));
    assert_eq!(a.table.rows.len(), 1);
    assert!(a.table.selection.marked.is_empty());
}

#[test]
fn copy_skip_cancel_and_hardlink_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = scanned(dir.path());
    let root = dir.path().join("data");
    let dest = dir.path().join("dest");
    fs::create_dir(&dest).unwrap();
    fs::write(dest.join("a.jpg"), b"other").unwrap();
    press(&mut a, " j ");
    let transfer = || Action::Transfer {
        dest: dest.clone(),
        copy: true,
        rename: false,
        preserve: false,
    };
    a.plan(transfer()).unwrap();
    wait(&mut a);
    let plan = a.plan.take().unwrap();
    let updates =
        actions::execute_with_updates(plan, Arc::new(AtomicBool::new(true)), bounded(1).0);
    assert!(a.table.reconcile(updates)[0].contains("Cancelled"));
    assert_eq!(a.table.selection.marked.len(), 2);
    a.plan(transfer()).unwrap();
    wait(&mut a);
    press(&mut a, "Y");
    wait(&mut a);
    assert_eq!(fs::read(dest.join("a.jpg")).unwrap(), b"other");
    assert_eq!(fs::read(dest.join("b.jpg")).unwrap(), b"same");
    assert_eq!(
        a.table.selection.marked,
        [root.join("a.jpg")].into_iter().collect()
    );
    assert_eq!(a.table.selection.logical, 4);
    assert_eq!(a.table.selection.savings, 4);
    assert_eq!(a.table.rows.len(), 4);
    press(&mut a, "\x1bojj\n");
    wait(&mut a);
    press(&mut a, "Y");
    wait(&mut a);
    assert_eq!(a.table.index.counts, [2]);
    assert!(a.table.selection.marked.is_empty());
    assert_eq!(a.table.rows.len(), 3);
    assert_eq!(
        a.table.data.groups[0].files[0].stamp,
        Stamp::read(&root.join("a.jpg")).unwrap()
    );
    assert_eq!(a.table.data.groups[0].files[0].stamp.links, 2);
}

#[test]
fn equal_group_keys_use_smallest_native_path() {
    let dir = tempfile::tempdir().unwrap();
    let a = scanned(dir.path());
    let original = &a.table.data.groups[0];
    let mut second = original.clone();
    for f in &mut second.files {
        f.path = PathBuf::from("/z").join(f.path.file_name().unwrap());
    }
    second.files[2].path = "/a".into();
    for groups in [
        vec![original.clone(), second.clone()],
        vec![second.clone(), original.clone()],
    ] {
        let mut table = Table::new(
            Results {
                groups,
                ..Default::default()
            },
            false,
        );
        for sort in 0..3 {
            table.query.groups = sort;
            table.index = Arc::new(Index::build(&table.data, &table.query));
            table.rebuild();
            assert_eq!(
                table.data.groups[table.rows[0].0].files[2].path,
                Path::new("/a")
            );
        }
    }
}

#[test]
fn new_reference_invalidates_plan_and_last_copy_needs_override() {
    let d = tempfile::tempdir().unwrap();
    let mut a = scanned(d.path());
    press(&mut a, " j j ");
    assert_eq!(a.table.selection.marked.len(), 2);
    assert!(a.note.contains("Last copy"));
    a.config.current.reference.push(d.path().join("data"));
    press(&mut a, "d");
    assert!(a.note.contains("rescan"));
    assert!(a.job.is_none());
    a.config.current.reference.clear();
    press(&mut a, "ajjjjjjj!Y");
    wait(&mut a);
    press(&mut a, "\nd");
    wait(&mut a);
    assert!(a.plan.as_ref().unwrap().all_copies);
    press(&mut a, "Y");
    assert_eq!(a.page(), Some(Page::Confirm));
    assert_eq!(a.confirmation_key(), 'A');
    press(&mut a, "Y\x1b");
    assert!(a.plan.is_none());
    assert_eq!(fs::read_dir(d.path().join("data")).unwrap().count(), 3);
}
#[test]
fn quit_prompt_cannot_turn_into_action_confirmation() {
    let d = tempfile::tempdir().unwrap();
    let mut a = scanned(d.path());
    press(&mut a, " dq");
    assert_eq!(a.page(), Some(Page::Confirm));
    wait(&mut a);
    assert_eq!(a.page(), Some(Page::Confirm));
    press(&mut a, "Y");
    assert!(a.done && a.job.is_none());
    assert_eq!(fs::read_dir(d.path().join("data")).unwrap().count(), 3);
}

/// Manual end-to-end debug benchmark: separate actual Core scans from widget latency.
#[test]
#[ignore = "creates 16000 disposable files"]
fn benchmark_local_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("some/nested/directories/with/longer/names");
    for i in 0..4 {
        let dir = root.join(i.to_string());
        fs::create_dir_all(&dir).unwrap();
        for n in 0..4000u32 {
            fs::write(dir.join(format!("file-{n}.bin")), n.to_le_bytes()).unwrap();
        }
    }
    let p = Profile {
        include: vec![root],
        one_fs: true,
        cache: false,
        ..Default::default()
    };
    for _ in 0..3 {
        let (tx, rx) = crossbeam_channel::unbounded();
        let start = Instant::now();
        let worker = thread::spawn(move || {
            rx.into_iter()
                .map(|s: String| (s, start.elapsed()))
                .collect::<Vec<_>>()
        });
        let data = scan::run(&p, Arc::default(), tx).unwrap();
        let scan = start.elapsed();
        let messages = worker.join().unwrap();
        let core = messages
            .iter()
            .find(|(s, _)| s.starts_with("Metadata 0/"))
            .unwrap()
            .1;
        let table = Table::new(data, false);
        assert_eq!(table.rows.len(), 20000);
        eprintln!(
            "core={core:.2?} post={:.2?} table={:.2?}",
            scan.saturating_sub(core),
            start.elapsed() - scan
        );
    }
}

#[test]
fn many_groups_keep_identity_across_sort_and_collapse() {
    let d = tempfile::tempdir().unwrap();
    let mut a = setup(d.path());
    press(&mut a, "\x1b");
    let groups = (0..10000u64)
        .map(|g| Group {
            key: g.to_string(),
            files: (0..2)
                .map(|i| Member {
                    path: format!("/root/{g}/{i}").into(),
                    reference: false,
                    stamp: Stamp {
                        id: (1, g * 2 + i),
                        size: 1 + g,
                        links: 1,
                        mtime: (0, 0),
                        ctime: (0, 0),
                    },
                })
                .collect(),
        })
        .collect();
    a.table = Table::new(
        Results {
            groups,
            ..Default::default()
        },
        false,
    );
    assert_eq!(a.table.rows.len(), 30000);
    press(&mut a, " ");
    let marked = a.table.selection.marked.clone();
    press(&mut a, "h");
    assert_eq!(a.table.rows.len(), 29998);
    assert_eq!(a.table.hidden, 0);
    press(&mut a, "g");
    wait(&mut a);
    press(&mut a, "g");
    wait(&mut a);
    assert_eq!(a.table.selection.marked, marked);
    assert_eq!(a.table.row().unwrap().0, 9999);
    let rendered = screen(&mut a, 80, 24);
    assert!(rendered.contains("#10000"));
    assert!(!rendered.contains("#4000 "));
}
