use crossbeam_channel::unbounded;
use kijanka::{
    model::{Algorithm, Evidence, Profile, Results, Tool},
    scan,
};
use std::{
    env, fs,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::Path,
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

// Core has process-global, write-once configuration. Set XDG before the
// child starts instead of mutating the threaded test runner's environment.
fn isolated(test: &str) -> bool {
    if env::var_os("KIJANKA_CORE_FIXTURE").is_some() {
        assert_eq!(
            env::var_os("KIJANKA_CORE_FIXTURE").unwrap(),
            env::current_dir().unwrap()
        );
        return true;
    }
    let tmp = tempfile::tempdir().unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args(["--exact", test])
        .current_dir(tmp.path())
        .env("KIJANKA_CORE_FIXTURE", tmp.path().canonicalize().unwrap())
        .env("XDG_CACHE_HOME", tmp.path().join("cache"))
        .env("XDG_CONFIG_HOME", tmp.path().join("config"))
        .env_remove("CZKAWKA_CACHE_PATH")
        .env_remove("CZKAWKA_CONFIG_PATH")
        .status()
        .unwrap();
    assert!(status.success());
    false
}

fn run(p: &Profile) -> (Results, Vec<String>) {
    let (tx, rx) = unbounded();
    let result = scan::run(p, Arc::default(), tx).unwrap();
    (result, rx.try_iter().collect())
}

#[test]
fn sampled_cache_and_cleanup() {
    if !isolated("sampled_cache_and_cleanup") {
        return;
    }
    use kijanka::{
        actions::{self, Action},
        model::Sampling,
    };
    use std::{
        collections::{HashMap, HashSet},
        os::unix::fs::FileExt,
    };
    fs::create_dir("data").unwrap();
    fs::create_dir("ref").unwrap();
    let source = Path::new("data/movie");
    let keeper = Path::new("ref/original");
    for path in [source, keeper] {
        fs::File::create(path).unwrap().set_len(64 << 20).unwrap();
    }
    let mut p = Profile {
        include: vec!["data".into()],
        reference: vec!["ref".into()],
        tool: Tool::Sampled,
        algorithm: Algorithm::Crc32,
        ..Profile::default()
    };
    let (r, progress) = run(&p);
    assert_eq!(r.groups.len(), 1, "{progress:?} {:?}", r.warnings);
    assert_eq!(r.evidence, Evidence::Sampled(Sampling::default()));
    assert_eq!(r.groups[0].files.len(), 2);
    assert!(r.groups[0].files.iter().any(|m| m.reference));
    assert!(
        progress
            .iter()
            .any(|s| s.contains("36.0 MiB read · 0 cached")),
        "{progress:?}"
    );
    let cache = Path::new("cache/kijanka/sample-v1.blake3");
    assert_eq!(cache.metadata().unwrap().len(), 2 * 64 + 32);
    assert!(
        run(&p)
            .1
            .iter()
            .any(|s| s.contains("0.0 B read · 2 cached"))
    );
    p.sample.blocks = 2;
    assert!(
        run(&p)
            .1
            .iter()
            .any(|s| s.contains("8.0 MiB read · 0 cached"))
    );
    p.sample.block_bytes = 4096;
    assert!(
        run(&p)
            .1
            .iter()
            .any(|s| s.contains("32.0 KiB read · 0 cached"))
    );
    let bytes = fs::read(cache).unwrap();
    p.tool = Tool::Hash;
    assert_eq!(run(&p).0.evidence, Evidence::Hash(Algorithm::Crc32));
    assert_eq!(bytes, fs::read(cache).unwrap());
    p.tool = Tool::Sampled;
    p.cache = false;
    assert!(
        run(&p)
            .1
            .iter()
            .any(|s| s.contains("32.0 KiB read · 0 cached"))
    );
    assert_eq!(bytes, fs::read(cache).unwrap());
    p.cache = true;
    let marked = HashSet::from([source.canonicalize().unwrap()]);
    let plan = |strict| actions::plan(&r, &marked, &HashMap::new(), Action::Delete, strict);
    assert!(plan(true).is_err());
    let report = actions::execute(plan(false).unwrap(), Arc::default(), unbounded().0);
    assert!(report[0].contains("not accepted") && source.exists());
    let mut confirmed = plan(false).unwrap();
    confirmed.accept_sample_risk();
    fs::OpenOptions::new()
        .write(true)
        .open(keeper)
        .unwrap()
        .write_all_at(b"x", (64 << 20) - 1)
        .unwrap();
    let report = actions::execute(confirmed, Arc::default(), unbounded().0);
    assert!(
        report[0].contains("mismatch") && source.exists(),
        "{report:?}"
    );
    let (changed, messages) = run(&p);
    assert!(changed.groups.is_empty());
    assert!(
        messages.iter().any(|s| s.contains("1 cached")),
        "{messages:?}"
    );
    fs::write(cache, b"corrupt").unwrap();
    assert!(
        run(&p)
            .0
            .warnings
            .iter()
            .any(|s| s.contains("Ignoring sample cache"))
    );
    fs::remove_file(cache).unwrap();
    symlink(keeper.canonicalize().unwrap(), cache).unwrap();
    let (recovered, _) = run(&p);
    assert!(recovered.groups.is_empty() && !recovered.warnings.is_empty());
    assert!(cache.is_symlink() && keeper.metadata().unwrap().len() == 64 << 20);
}

#[test]
fn cache_and_hash() {
    if !isolated("cache_and_hash") {
        return;
    }
    fs::create_dir("data").unwrap();
    let mut contents = vec![3; 20000];
    for path in ["data/a", "data/b"] {
        fs::write(path, &contents).unwrap();
    }
    contents[10000] = 4; // same size and same first and last 4 KiB
    fs::write("data/c", contents).unwrap();
    let mut p = Profile {
        include: vec!["data".into()],
        cache_min: 1,
        prehash_min: 1,
        ..Profile::default()
    };
    let (first, events) = run(&p);
    assert!(first.warnings.is_empty(), "{:?}", first.warnings);
    assert_eq!(first.groups.len(), 1);
    assert_eq!(first.groups[0].files.len(), 2);
    assert_eq!(first.groups[0].key.len(), 64);
    assert!(
        events.iter().any(|e| e.starts_with("[...] Scanning")),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| e.contains("Full hash") && e.contains("KiB")),
        "{events:?}"
    );
    let (second, events) = run(&p);
    assert_eq!(second.groups[0].key, first.groups[0].key);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.contains("loaded") && e.contains('3'))
            .count(),
        2,
        "{events:?}"
    );
    assert!(
        events.iter().any(|e| e.ends_with("Full hash: 0")),
        "{events:?}"
    );
    fs::write("data/b", vec![7; 20000]).unwrap();
    // Core's cache keys have whole-second resolution.
    fs::File::open("data/b")
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(12345))
        .unwrap();
    assert!(run(&p).0.groups.is_empty());
    let cache = fs::read_dir("cache/kijanka")
        .unwrap()
        .filter_map(|entry| {
            let path = entry.unwrap().path();
            (path.extension().is_some_and(|ext| ext == "bin")).then_some(path)
        })
        .collect::<Vec<_>>();
    assert_eq!(cache.len(), 2);
    for file in &cache {
        fs::write(file, []).unwrap();
    }
    p.cache = false;
    assert!(run(&p).0.warnings.is_empty());
    assert!(cache.iter().all(|f| f.metadata().unwrap().len() == 0));
    p.cache = true;
    fs::copy("data/a", "data/b").unwrap();
    let recovered = run(&p).0;
    assert_eq!(recovered.groups.len(), 1);
    assert!(
        recovered.warnings.iter().any(|w| w.contains("cache")),
        "{:?}",
        recovered.warnings
    );
}

#[test]
fn private_cache_and_thumbnail_storage() {
    if !isolated("private_cache_and_thumbnail_storage") {
        return;
    }
    fs::create_dir("data").unwrap();
    let mut p = Profile {
        include: vec!["data".into()],
        tool: Tool::SimilarVideos,
        cache: false,
        ..Profile::default()
    };
    scan::preflight(&p).unwrap();
    let cache = Path::new("cache/kijanka");
    let thumbnails = cache.join("video_thumbnails");
    for dir in [cache, &thumbnails] {
        let m = dir.symlink_metadata().unwrap();
        assert_eq!(m.mode() & 0o777, 0o700);
        assert_eq!(m.uid(), rustix::process::geteuid().as_raw());
    }
    for dir in [&thumbnails, cache] {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o750)).unwrap();
        for tool in [Tool::SimilarVideos, Tool::VideoOptimizer] {
            p.tool = tool;
            let error = scan::preflight(&p).unwrap_err();
            assert!(format!("{error:#}").contains("0700"), "{error:#}");
        }
        assert_eq!(dir.metadata().unwrap().mode() & 0o777, 0o750);
    }
}

#[test]
fn unsafe_cache_is_not_repaired_or_used() {
    if !isolated("unsafe_cache_is_not_repaired_or_used") {
        return;
    }
    fs::create_dir("data").unwrap();
    for file in ["data/a", "data/b"] {
        fs::write(file, [42; 8192]).unwrap();
    }
    let cache = Path::new("cache/kijanka");
    fs::create_dir_all(cache).unwrap();
    fs::set_permissions(cache, fs::Permissions::from_mode(0o755)).unwrap();
    for tool in [Tool::Hash, Tool::Sampled] {
        let p = Profile {
            include: vec!["data".into()],
            tool,
            min: 1,
            cache_min: 1,
            ..Profile::default()
        };
        let (r, _) = run(&p);
        assert_eq!(r.groups.len(), 1, "{:?}", r.warnings);
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("Cache disabled") && w.contains("0700"))
        );
        assert_eq!(cache.metadata().unwrap().mode() & 0o777, 0o755);
        assert_eq!(fs::read_dir(cache).unwrap().count(), 0);
    }
}

#[test]
fn cache_redirection_is_refused() {
    if !isolated("cache_redirection_is_refused") {
        return;
    }
    for dir in ["data", "protected"] {
        fs::create_dir(dir).unwrap();
        fs::write(format!("{dir}/copy"), b"content").unwrap();
    }
    let profile = Profile {
        include: vec!["data".into()],
        reference: vec!["protected".into()],
        cache_min: 1,
        prehash_min: 1,
        ..Default::default()
    };
    assert_eq!(run(&profile).0.groups.len(), 1);
    fs::rename("cache/kijanka", "cache/original").unwrap();
    symlink("../protected", "cache/kijanka").unwrap();
    let result = run(&profile).0;
    assert_eq!(result.groups.len(), 1);
    assert!(result.warnings.iter().any(|w| w.contains("Cache disabled")));
    assert_eq!(fs::read_dir("protected").unwrap().count(), 1);
}

#[test]
fn reference_and_aliases() {
    if !isolated("reference_and_aliases") {
        return;
    }
    fs::create_dir_all("data/refs").unwrap();
    fs::create_dir_all("data/skip").unwrap();
    symlink("data/refs", "alias").unwrap();
    for file in [
        "data/a.txt",
        "data/refs/b.txt",
        "data/refs/c.txt",
        "data/skip/d.txt",
        "data/skipme.txt",
        "data/e.bmp",
    ] {
        fs::write(file, "match").unwrap();
    }
    for file in ["data/d.txt", "data/e.txt"] {
        fs::write(file, "ordinary").unwrap();
    }
    fs::hard_link("data/a.txt", "data/alias.txt").unwrap();
    fs::hard_link("data/a.txt", "outside").unwrap();
    let mut p = Profile {
        include: vec!["data".into(), "data/refs".into(), "data/.".into()],
        reference: vec!["alias".into()],
        exclude: vec!["data/skip".into()],
        exclude_patterns: vec!["*skipme*".into()],
        extensions: vec![".TXT".into()],
        cache: false,
        algorithm: Algorithm::Xxh3,
        ..Profile::default()
    };
    let r = run(&p).0;
    assert_eq!(
        r.references,
        [Path::new("data/refs").canonicalize().unwrap()]
    );
    assert_eq!(r.groups.len(), 1);
    let files = &r.groups[0].files;
    assert_eq!(files.len(), 4, "{files:?}");
    assert_eq!(files.iter().filter(|f| f.reference).count(), 2);
    assert_eq!(
        files
            .iter()
            .filter(|f| f.stamp.links == 3 && !f.reference)
            .count(),
        2
    );
    p.reference.push("data/skip".into());
    let r = run(&p).0;
    assert_eq!(r.references.len(), 2);
    assert_eq!(r.groups[0].files.len(), 4);
    p.reference.clear();
    p.recursive = false;
    p.include.truncate(1);
    let r = run(&p).0;
    assert_eq!(r.groups.len(), 1); // ordinary pair only; aliases are not independent
    assert_eq!(r.groups[0].files[0].stamp.size, 8);
    p.exclude.push("data".into());
    assert!(scan::run(&p, Arc::default(), unbounded().0).is_err());
    p.exclude = vec!["missing".into()];
    assert!(scan::run(&p, Arc::default(), unbounded().0).is_err());
}

#[test]
fn inaccessible_and_invalid() {
    if !isolated("inaccessible_and_invalid") {
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all("data/locked\nfolder").unwrap();
    let locked = Path::new("data/locked\nfolder");
    let mut p = Profile {
        include: vec!["data".into()],
        cache: false,
        ..Profile::default()
    };
    fs::set_permissions(locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(locked).is_err() {
        let r = run(&p).0;
        assert!(
            r.warnings
                .iter()
                .any(|w| w.contains("locked\\nfolder") && !w.contains('\n')),
            "{:?}",
            r.warnings
        );
        p.reference.push(locked.into());
        assert!(scan::run(&p, Arc::default(), unbounded().0).is_err());
        p.reference.clear();
    }
    fs::set_permissions(locked, fs::Permissions::from_mode(0o700)).unwrap();
    p.exclude_patterns.push("no-wildcard".into());
    assert!(scan::run(&p, Arc::default(), unbounded().0).is_err());
    p.exclude_patterns.clear();
    p.min = 0;
    assert!(scan::run(&p, Arc::default(), unbounded().0).is_err());
}

#[test]
fn cancellation() {
    if !isolated("cancellation") {
        return;
    }
    fs::create_dir("data").unwrap();
    for file in ["data/a", "data/b"] {
        fs::File::create(file).unwrap().set_len(64 << 20).unwrap();
    }
    let p = Profile {
        include: vec!["data".into()],
        cache: false,
        ..Profile::default()
    };
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let (tx, rx) = unbounded();
    let worker = std::thread::spawn(move || scan::run(&p, flag, tx));
    while !rx
        .recv_timeout(Duration::from_secs(10))
        .unwrap()
        .contains("Scanning")
    {}
    stop.store(true, Ordering::Relaxed);
    assert!(
        worker
            .join()
            .unwrap()
            .unwrap_err()
            .to_string()
            .contains("cancelled")
    );
}
