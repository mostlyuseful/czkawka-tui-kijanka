use kijanka::{
    actions::{self, Action},
    model::{Finding, Profile, Results, Tool},
    scan,
};
use std::{fs, path::Path, sync::Arc};

fn scan(p: &Profile) -> Results {
    scan::run(p, Arc::default(), crossbeam_channel::unbounded().0).unwrap()
}

fn plan(data: &Results, path: &Path) -> actions::Plan {
    actions::plan(
        data,
        &[path.to_owned()].into(),
        &Default::default(),
        Action::Rename,
        false,
    )
    .unwrap()
}

#[test]
fn no_clobber_before_or_after_review_and_no_stale_renames() {
    let dir = tempfile::tempdir().unwrap();
    let mut profile = Profile {
        tool: Tool::BadNames,
        include: vec![dir.path().to_owned()],
        ..Profile::default()
    };
    let path = dir.path().join("old.TXT");
    let dest = dir.path().join("old.txt");
    fs::write(&path, "source").unwrap();
    fs::write(&dest, "destination").unwrap();
    let data = scan(&profile);
    assert_eq!(data.findings[&path], Finding::Rename(dest.clone()));
    let run = |p| actions::execute(p, Arc::default(), crossbeam_channel::unbounded().0);
    let collision = plan(&data, &path);
    assert!(
        collision
            .lines
            .iter()
            .any(|s| s.contains("SKIP") && s.contains("destination conflict"))
    );
    assert!(run(collision)[0].starts_with("SKIP"));
    fs::remove_file(&dest).unwrap();
    let late = plan(&data, &path);
    fs::write(&dest, "late").unwrap();
    assert!(run(late)[0].starts_with("FAILED"));
    assert_eq!(fs::read(&dest).unwrap(), b"late");
    assert_eq!(fs::read(&path).unwrap(), b"source");
    fs::remove_file(&dest).unwrap();
    let stale = plan(&data, &path);
    fs::write(&path, "changed").unwrap();
    assert!(run(stale)[0].starts_with("FAILED"));
    assert_eq!(fs::read(&path).unwrap(), b"changed");
    assert!(!dest.exists());
    profile.inspection.lower_extension = false;
    assert!(scan(&profile).groups.is_empty());
}

#[test]
fn extensionless_opt_in_and_cancellation_before_publish() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("picture");
    let control = dir.path().join("normal.png");
    image::RgbImage::new(32, 32).save(&control).unwrap();
    fs::copy(&control, &path).unwrap();
    fs::write(dir.path().join("ambiguous.txt"), b"not definitive").unwrap();
    let mut profile = Profile {
        tool: Tool::BadExtensions,
        include: vec![dir.path().to_owned()],
        ..Profile::default()
    };
    assert!(scan(&profile).groups.is_empty());
    profile.inspection.no_extension = true;
    let data = scan(&profile);
    assert_eq!(data.groups.len(), 1);
    let dest = path.with_extension("png");
    assert_eq!(data.findings[&path], Finding::Rename(dest.clone()));
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let report = actions::execute(plan(&data, &path), stop, crossbeam_channel::unbounded().0);
    assert!(report.last().unwrap().starts_with("Cancelled"));
    assert!(!dest.exists() && path.exists());
}
