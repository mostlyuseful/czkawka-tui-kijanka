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
fn scanned(path: &Path) -> App {
    let mut a = setup(path);
    let data = path.join("data");
    fs::create_dir(&data).unwrap();
    for name in ["a.jpg", "b.jpg", "c.jpg"] {
        fs::write(data.join(name), b"same").unwrap();
    }
    a.config.current.cache = false;
    a.config.current.include.push(data);
    press(&mut a, "s");
    wait(&mut a);
    assert_eq!(a.table.rows.len(), 4, "{}", a.note);
    a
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
    assert!(a.config.settings.profiles.contains_key("first"));
    press(&mut a, "rjrx\n");
    assert!(a.config.settings.profiles.contains_key("firstx"));
    press(&mut a, "rjd\n");
    assert!(a.config.settings.profiles.contains_key("firstx"));
    press(&mut a, "dY");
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
    assert!(a.table.rows.is_empty());
    assert!(!file.exists(), "{:?}", a.report);
    assert!(d.path().join("data/a.jpg").is_file());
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

#[test]
fn many_groups_keep_identity_across_sort_and_collapse() {
    let d = tempfile::tempdir().unwrap();
    let mut a = setup(d.path());
    press(&mut a, "\x1b");
    let groups = (0..10000u64)
        .map(|g| Group {
            hash: g.to_string(),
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
