use kijanka::{
    actions::{self, Action},
    model::{Evidence, Profile, Tool},
    scan,
};
use std::{
    fs,
    sync::{Arc, atomic::AtomicBool},
};

#[test]
fn name_options_sizes_and_reference_aliases() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let refs = dir.path().join("refs");
    fs::create_dir(&data).unwrap();
    fs::create_dir(&refs).unwrap();
    let p = &mut Profile {
        tool: Tool::Name,
        include: vec![data.clone()],
        reference: vec![refs.clone()],
        ..Profile::default()
    };
    fs::write(refs.join("File"), b"small").unwrap();
    fs::write(data.join("FILE"), b"longer").unwrap();
    fs::write(data.join("else"), b"other").unwrap();
    let run = |p: &Profile| scan::run(p, Arc::default(), crossbeam_channel::unbounded().0).unwrap();
    let r = run(p);
    assert_eq!(r.groups.len(), 1);
    assert_eq!(r.groups[0].files.len(), 2);
    assert!(r.groups[0].files.iter().any(|f| f.stamp.size == 6));
    p.case_sensitive_names = true;
    assert!(run(p).groups.is_empty());
    p.case_sensitive_names = false;
    p.match_size_with_name = true;
    assert!(run(p).groups.is_empty());
    fs::write(data.join("FILE"), b"small").unwrap();
    assert_eq!(run(p).groups[0].files.len(), 2);
    p.tool = Tool::Size;
    let r = run(p);
    assert_eq!(r.evidence, Evidence::Size);
    assert_eq!(r.groups[0].files.len(), 3);
    fs::remove_file(data.join("else")).unwrap();
    fs::remove_file(data.join("FILE")).unwrap();
    fs::hard_link(refs.join("File"), data.join("FILE")).unwrap();
    for tool in [Tool::Size, Tool::Name] {
        p.tool = tool;
        assert!(run(p).groups.is_empty());
        assert!(
            scan::run(
                p,
                Arc::new(AtomicBool::new(true)),
                crossbeam_channel::unbounded().0
            )
            .is_err()
        );
    }
}

#[test]
fn mixed_group_checked_before_first_write_and_keeper_mandatory() {
    let dir = tempfile::tempdir().unwrap();
    let files = ["a", "b", "c"].map(|name| dir.path().join(name));
    for (p, value) in files.iter().zip(["same", "same", "diff"]) {
        fs::write(p, value).unwrap();
    }
    let p = Profile {
        include: vec![dir.path().into()],
        tool: Tool::Size,
        ..Profile::default()
    };
    let r = scan::run(&p, Arc::default(), crossbeam_channel::unbounded().0).unwrap();
    let plan = |files: &[std::path::PathBuf], action| {
        actions::plan(
            &r,
            &files.iter().cloned().collect(),
            &Default::default(),
            action,
            false,
        )
    };
    assert!(plan(&files, Action::Delete).is_err());
    assert!(plan(&files[1..], Action::Hardlink).is_err());
    let plan = plan(&files[1..], Action::Delete).unwrap();
    assert!(!plan.requires_sample_consent());
    let report = actions::execute(plan, Arc::default(), crossbeam_channel::unbounded().0);
    assert_eq!(
        report
            .iter()
            .filter(|l| l.contains("Blake3 mismatch"))
            .count(),
        2
    );
    assert!(files.iter().all(|p| p.exists()));
}
