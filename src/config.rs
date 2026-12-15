use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use kijanka::model::{Profile, clean, show};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Parser, Debug)]
#[command(
    version,
    about = "Interactive duplicate review on the host filesystem. Run inside tmux for persistent sessions."
)]
pub struct Cli {
    /// Replace the included roots for this session
    pub directories: Vec<PathBuf>,
    /// Protected original directory (repeatable)
    #[arg(long)]
    pub reference: Vec<PathBuf>,
    /// Omit this subtree (repeatable)
    #[arg(long)]
    pub exclude: Vec<PathBuf>,
    #[arg(long)]
    pub profile: Option<String>,
    /// Start scanning on launch; never initiate cleanup
    #[arg(long)]
    pub scan: bool,
    /// Override terminal graphics detection for this session
    #[arg(long,value_parser=["auto","kitty","sixel","iterm2","blocks","text"])]
    pub protocol: Option<String>,
    /// Always rehash every retained file for each operation
    #[arg(long)]
    pub strict: bool,
}

// A single command catalogue drives dispatch, binding validation, help and palette.
pub const COMMANDS: &[(&str, char, &str)] = &[
    ("scan", 's', "Start hash scan"),
    ("cancel", 'x', "Cancel work"),
    ("settings", 'c', "Directories and scan options"),
    ("profiles", 'r', "Manage profiles"),
    ("filter", '/', "Filter by path"),
    ("mark", ' ', "Toggle file"),
    ("select", 'a', "Selection rules / custom"),
    ("keeper", 'K', "Choose keeper"),
    ("actions", 'o', "File operations"),
    ("trash", 'd', "Review trash"),
    ("preview", 'p', "Toggle image preview"),
    ("full", 'f', "Fullscreen results"),
    ("image", 'P', "Fullscreen image"),
    ("details", 'i', "File details / full path"),
    ("groups", 'g', "Cycle group sort"),
    ("files", 't', "Cycle file sort"),
    ("aliases", 'u', "Show/hide hardlink aliases"),
    ("next", ']', "Next group"),
    ("previous", '[', "Previous group"),
    ("sidebar", 'b', "Toggle tools"),
    ("report", 'w', "Warnings and last report"),
    ("help", '?', "Keyboard help"),
    ("palette", ':', "Search commands"),
    ("quit", 'q', "Quit"),
];
pub const PROTOCOLS: [&str; 6] = ["auto", "kitty", "sixel", "iterm2", "blocks", "text"];
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub version: u8,
    pub protocol: String,
    pub strict: bool,
    pub bindings: BTreeMap<String, char>,
    pub last: Profile,
    pub profiles: BTreeMap<String, Profile>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            protocol: "auto".into(),
            strict: false,
            bindings: BTreeMap::new(),
            last: Profile::default(),
            profiles: BTreeMap::new(),
        }
    }
}
impl Settings {
    pub fn key(&self, cmd: &str) -> char {
        self.bindings
            .get(cmd)
            .copied()
            .unwrap_or_else(|| COMMANDS.iter().find(|k| k.0 == cmd).unwrap().1)
    }
    pub fn command(&self, key: char) -> Option<&'static str> {
        COMMANDS.iter().find(|k| self.key(k.0) == key).map(|k| k.0)
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.version == 1,
            "Unsupported config version {}",
            self.version
        );
        ensure!(
            PROTOCOLS.contains(&self.protocol.as_str()),
            "Unknown protocol: {}",
            self.protocol
        );
        let mut keys: HashSet<char> = "hjkl".chars().collect();
        for (cmd, _, _) in COMMANDS {
            let key = self.key(cmd);
            ensure!(
                !key.is_control() && clean(&key.to_string()) == key.to_string() && keys.insert(key),
                "Conflicting or reserved binding: {cmd} = {key:?}"
            );
        }
        for cmd in self.bindings.keys() {
            ensure!(
                COMMANDS.iter().any(|k| k.0 == cmd),
                "Unknown binding: {cmd}"
            );
        }
        for (name, p) in self
            .profiles
            .iter()
            .map(|(n, p)| (n.as_str(), p))
            .chain([("last", &self.last)])
        {
            valid_name(name)?;
            for path in p
                .include
                .iter()
                .chain(&p.reference)
                .chain(&p.exclude)
                .chain(&p.preferred)
            {
                ensure!(
                    path.is_absolute(),
                    "{name}: expected absolute path, got {}",
                    show(path)
                );
            }
            ensure!(
                p.min >= 1
                    && p.max >= p.min
                    && p.max <= i64::MAX as u64
                    && p.cache_min <= i64::MAX as u64
                    && p.prehash_min <= i64::MAX as u64,
                "{name}: invalid file size limits"
            );
        }
        Ok(())
    }
}

pub fn valid_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && name.trim() == name && clean(name) == name,
        "Use a nonempty profile name without control characters or surrounding spaces"
    );
    Ok(())
}
pub fn absolute(p: &Path) -> Result<PathBuf> {
    ensure!(!p.as_os_str().is_empty(), "Empty directory");
    let p = std::path::absolute(p)?;
    ensure!(
        p.to_str().is_some(),
        "Configuration requires UTF-8 paths: {p:?}"
    );
    Ok(p)
}
fn session(p: &Profile) -> Profile {
    let mut out = p.clone();
    if !p.custom.remember {
        out.custom = Default::default();
    }
    out
}

pub struct Config {
    pub settings: Settings,
    pub current: Profile,
    pub transient: bool,
    pub forced_strict: bool,
    pub warning: Option<String>,
    path: PathBuf,
    original: Option<String>,
}
impl Config {
    pub fn load(args: &Cli) -> Result<Self> {
        let root = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
            .context("Set XDG_CONFIG_HOME or HOME")?;
        Self::open(args, root.join("kijanka/config.toml"))
    }
    pub(crate) fn open(args: &Cli, path: PathBuf) -> Result<Self> {
        let read = || -> Result<(Settings, Option<String>)> {
            let raw = match fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    return Ok((Settings::default(), None));
                }
                Err(e) => return Err(e.into()),
            };
            let s: Settings = toml::from_str(&raw)?;
            s.validate()?;
            Ok((s, Some(raw)))
        };
        let (settings, original, warning) = match read() {
            Ok((s, o)) => (s, o, None),
            Err(e) => {
                let warning = format!(
                    "{}: {e:#}. Settings read-only; using defaults until repaired.",
                    show(&path)
                );
                if args.scan || args.profile.is_some() {
                    bail!("{}", clean(&warning));
                }
                (Settings::default(), None, Some(warning))
            }
        };
        let mut current = match &args.profile {
            Some(name) => settings
                .profiles
                .get(name)
                .with_context(|| format!("Unknown profile {:?}; create it via Profiles", name))?,
            None => &settings.last,
        }
        .clone();
        let mut transient = false;
        for (src, dst) in [
            (&args.directories, &mut current.include),
            (&args.reference, &mut current.reference),
            (&args.exclude, &mut current.exclude),
        ] {
            if !src.is_empty() {
                *dst = src.iter().map(|p| absolute(p)).collect::<Result<_>>()?;
                transient = true;
            }
        }
        ensure!(
            !args.scan || !current.include.is_empty(),
            "--scan requires at least one included directory"
        );
        Ok(Self {
            settings,
            current,
            transient,
            forced_strict: args.strict,
            warning,
            path,
            original,
        })
    }
    pub fn strict(&self) -> bool {
        self.forced_strict || self.settings.strict
    }
    pub fn snapshot(&self) -> Profile {
        session(&self.current)
    }
    pub fn persist(&mut self) -> Result<()> {
        ensure!(
            self.warning.is_none(),
            "Configuration is read-only. Repair {} first",
            show(&self.path)
        );
        if !self.transient {
            self.settings.last = self.snapshot();
        }
        self.settings.validate()?;
        let data = toml::to_string_pretty(&self.settings)?;
        if self.original.as_ref() == Some(&data) {
            return Ok(());
        }
        let dir = self.path.parent().unwrap();
        // A missing root cannot currently contain the config, but newly
        // creating it here (e.g. a missing XDG parent) would be unsafe.
        let mut protected = vec![];
        for path in &self.current.reference {
            match path.canonicalize() {
                Ok(p) => protected.push(p),
                Err(e) if e.kind() == io::ErrorKind::NotFound && !dir.starts_with(path) => (),
                Err(e) => return Err(e.into()),
            }
        }
        kijanka::actions::check_storage(dir, &protected)?;
        fs::create_dir_all(dir)?;
        let mut temp = tempfile::NamedTempFile::new_in(dir)?;
        temp.write_all(data.as_bytes())?;
        temp.as_file().sync_all()?;
        if let Some(old) = &self.original {
            ensure!(
                fs::read_to_string(&self.path)? == *old,
                "Config changed externally; refusing to overwrite"
            );
            temp.persist(&self.path)?;
        } else {
            temp.persist_noclobber(&self.path)?;
        }
        self.original = Some(data);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_roundtrip() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("app.toml");
        let args = Cli::parse_from(["kijanka"]);
        let mut cfg = Config::open(&args, path.clone())?;
        cfg.current.include.push("/a".into());
        cfg.current.exclude.push("/a/tmp".into());
        cfg.current.custom.values[0] = "secret".into();
        cfg.settings
            .profiles
            .insert("photos".into(), cfg.snapshot());
        cfg.current.include = vec!["/b".into()];
        cfg.settings
            .profiles
            .insert("backups".into(), cfg.snapshot());
        cfg.persist()?;
        let cli = Cli::parse_from(["kijanka", "--profile", "photos", "--reference", "ref", "/c"]);
        let mut other = Config::open(&cli, path.clone())?;
        assert!(other.transient);
        assert_eq!(other.current.include, [PathBuf::from("/c")]);
        assert_eq!(other.current.exclude, cfg.current.exclude);
        assert!(other.current.reference[0].is_absolute());
        other.persist()?;
        let restored = Config::open(&args, path.clone())?;
        assert_eq!(restored.current.include, cfg.current.include);
        assert_eq!(restored.settings.profiles.len(), 2);
        assert!(restored.current.custom.values[0].is_empty());
        fs::write(&path, "[bindings]\nmark='j'\n")?;
        let mut bad = Config::open(&args, path.clone())?;
        assert!(bad.warning.is_some());
        assert!(bad.persist().is_err());
        assert!(Config::open(&cli, path.clone()).is_err());
        assert!(fs::read_to_string(path)?.contains("mark='j'"));
        Ok(())
    }
}
