use kijanka::{
    actions::{self, Action},
    model::{Finding, Profile, Results, Tool},
    review::{self, Rule},
    scan,
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::Path,
    sync::{Arc, atomic::AtomicBool},
};

fn profile(dir: &Path, tool: Tool) -> Profile {
    Profile {
        include: vec![dir.into()],
        tool,
        ..Profile::default()
    }
}
fn scan(p: &Profile) -> Results {
    scan::run(p, Arc::default(), crossbeam_channel::unbounded().0).unwrap()
}
fn delete(data: &Results, path: &Path) -> Vec<String> {
    let marked = [path.to_owned()].into();
    assert!(actions::plan(data, &marked, &Default::default(), Action::Hardlink, false).is_err());
    let plan = actions::plan(data, &marked, &Default::default(), Action::Delete, false).unwrap();
    assert!(!plan.all_copies);
    actions::execute(plan, Arc::default(), crossbeam_channel::unbounded().0)
}

#[test]
fn empty_files_require_unchanged_evidence_and_explicit_content_options() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let mut p = profile(dir, Tool::EmptyFiles);
    let zero = dir.join("zero");
    fs::write(&zero, []).unwrap();
    fs::write(dir.join("nul"), [0; 16]).unwrap();
    fs::write(dir.join("spaces"), "  ").unwrap();
    fs::write(dir.join("text"), "日本").unwrap();
    let data = scan(&p);
    assert_eq!(data.groups.len(), 1);
    fs::write(&zero, "now occupied").unwrap();
    assert!(delete(&data, &zero)[0].starts_with("FAILED"));
    assert_eq!(fs::read(&zero).unwrap(), b"now occupied");
    p.filesystem.nulls = true;
    let data = scan(&p);
    assert_eq!(data.groups.len(), 1);
    assert_eq!(data.groups[0].files[0].path, dir.join("nul"));
    p.filesystem.non_graphic = true;
    assert_eq!(scan(&p).groups.len(), 3);
    assert!(delete(&data, &dir.join("nul"))[0].starts_with("OK"));
    assert!(dir.join("text").exists());
}

#[test]
fn empty_tree_rechecked_before_trash_or_bottom_up_removal() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let root = dir.join("tree");
    let child = root.join("child");
    let p = profile(dir, Tool::EmptyFolders);
    fs::create_dir_all(&child).unwrap();
    let data = scan(&p);
    assert_eq!(data.groups.len(), 1);
    assert!(matches!(&data.findings[&root], Finding::EmptyTree(t) if t.len()==2));
    fs::write(child.join("new"), "keep").unwrap();
    assert!(delete(&data, &root)[0].starts_with("FAILED"));
    assert!(scan(&p).groups.is_empty());
    assert_eq!(fs::read(child.join("new")).unwrap(), b"keep");
    fs::remove_file(child.join("new")).unwrap();
    let locked = dir.join("locked");
    fs::create_dir(&locked).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_err() {
        let data = scan(&p);
        assert!(!data.warnings.is_empty());
        assert_eq!(data.groups.len(), 1);
    }
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(delete(&scan(&p), &root)[0].starts_with("OK"));
    assert!(!root.exists() && locked.exists());
}

#[test]
fn invalid_link_not_target_and_repair_blocks_deletion() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let link = dir.join("link");
    let cycle = dir.join("cycle");
    let target = dir.join("new");
    let p = profile(dir, Tool::InvalidSymlinks);
    symlink("new", &link).unwrap();
    symlink("cycle", &cycle).unwrap();
    let data = scan(&p);
    assert_eq!(data.groups.len(), 2);
    assert!(data.groups.iter().any(|g| g.key.contains("loop")));
    fs::write(&target, "keep").unwrap();
    assert!(delete(&data, &link)[0].starts_with("FAILED"));
    assert!(link.is_symlink());
    assert!(delete(&data, &cycle)[0].starts_with("OK"));
    assert!(!cycle.is_symlink());
    assert!(scan(&p).groups.is_empty());
    assert_eq!(fs::read(target).unwrap(), b"keep");
}

#[test]
fn rank_and_filter_before_limit_and_match_custom_suffix() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let mut p = profile(dir, Tool::BigFiles);
    p.reference.push(dir.join("ref"));
    fs::create_dir(&p.reference[0]).unwrap();
    for (name, len) in [
        ("ref/protected", 30),
        ("mid", 5),
        ("small", 1),
        ("max.OLD", 10),
        ("zero", 0),
    ] {
        fs::write(dir.join(name), vec![1; len]).unwrap();
    }
    p.filesystem.limit = 2;
    let sizes = |p: &Profile| {
        scan(p)
            .groups
            .iter()
            .map(|g| g.files[0].stamp.size)
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(&p), [10, 5]);
    p.filesystem.smallest = true;
    assert_eq!(sizes(&p), [1, 5]);
    p.tool = Tool::Temporary;
    p.filesystem.suffixes = vec![".old".into()];
    let data = scan(&p);
    assert_eq!(data.groups.len(), 1);
    assert_eq!(data.groups[0].key, "suffix .old");
    let file = dir.join("max.OLD");
    let visible = [file.clone()].into();
    let (marked, keep) =
        review::apply(&data, &Default::default(), &visible, &Rule::All, None, true).unwrap();
    assert!(keep.is_empty());
    assert_eq!(marked, visible);
    let plan = actions::plan(
        &data,
        &marked,
        &keep,
        Action::Transfer {
            dest: dir.join("copy"),
            copy: true,
            preserve: false,
            rename: false,
        },
        false,
    )
    .unwrap();
    let report = actions::execute(plan, Arc::default(), crossbeam_channel::unbounded().0);
    assert!(report[0].starts_with("OK"), "{report:?}");
    assert_eq!(
        fs::read(dir.join("copy/max.OLD")).unwrap(),
        fs::read(&file).unwrap()
    );
    for tool in [
        Tool::Temporary,
        Tool::BigFiles,
        Tool::InvalidSymlinks,
        Tool::EmptyFiles,
        Tool::EmptyFolders,
    ] {
        let p = profile(dir, tool);
        let plan = scan::run(
            &p,
            Arc::new(AtomicBool::new(true)),
            crossbeam_channel::unbounded().0,
        );
        assert!(plan.unwrap_err().to_string().contains("cancelled"));
    }
}
