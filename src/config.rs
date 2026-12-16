use anyhow::{Context, Result, bail, ensure};
use clap::Parser;
use kijanka::model::{Profile, Tool, clean, show};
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
    about = "Interactive file review on the host filesystem. Run inside tmux for persistent sessions."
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
    /// Choose a scan tool for this session
    #[arg(long, value_enum, conflicts_with = "sampled")]
    pub tool: Option<Tool>,
    /// Probabilistic BLAKE3 instead of full hashing (session override)
    #[arg(long, conflicts_with = "strict")]
    pub sampled: bool,
    /// Number of interior samples per file (1..=4096); requires --sampled
    #[arg(long, requires = "sampled")]
    pub sample_blocks: Option<u32>,
    /// Bytes per block (1 B to 64 MiB); requires --sampled. Binary units: 512K, 1.5M, 2MiB
    #[arg(long, requires = "sampled", value_parser = parse_sample_bytes)]
    pub sample_bytes: Option<u32>,
    /// Always rehash every retained file for each operation
    #[arg(long)]
    pub strict: bool,
}

// A single command catalogue drives dispatch, binding validation, help and palette.
pub const COMMANDS: &[(&str, char, &str)] = &[
    ("scan", 's', "Start scan"),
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
// Within a panel, keys may be reused from the workspace or another panel.
// Navigation, editing keys and destructive confirmation letters stay fixed.
pub const PANEL_KEYS: &[(&str, char, &str)] = &[
    ("setup_browse", 'b', "Browse for a directory"),
    ("setup_role", 'r', "Change directory role"),
    ("setup_remove", 'd', "Remove directory from setup"),
    ("setup_scan", 's', "Review effective roots before scanning"),
    ("profile_new", 'n', "Save current setup as a new profile"),
    (
        "profile_overwrite",
        's',
        "Overwrite the highlighted profile",
    ),
    ("profile_rename", 'r', "Rename profile"),
    ("profile_delete", 'd', "Delete profile"),
    ("selection_scope", 'g', "Switch group / filtered scope"),
    ("selection_override", '!', "Change keep-one protection"),
    ("selection_apply", 'a', "Apply selection preview"),
    ("transfer_browse", 'b', "Browse for a destination"),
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
        self.bindings.get(cmd).copied().unwrap_or_else(|| {
            COMMANDS
                .iter()
                .chain(PANEL_KEYS)
                .find(|k| k.0 == cmd)
                .unwrap()
                .1
        })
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
        let mut local = HashSet::new();
        for (cmd, _, _) in PANEL_KEYS {
            let key = self.key(cmd);
            let (panel, _) = cmd.split_once('_').unwrap();
            ensure!(
                !key.is_whitespace()
                    && !key.is_control()
                    && clean(&key.to_string()) == key.to_string()
                    && !"hjkl".contains(key)
                    && key != self.key("help")
                    && local.insert((panel, key)),
                "Conflicting or reserved binding: {cmd} = {key:?}"
            );
        }
        for cmd in self.bindings.keys() {
            ensure!(
                COMMANDS.iter().chain(PANEL_KEYS).any(|k| k.0 == cmd),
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
            p.image.validate()?;
            p.video.validate()?;
            p.music.validate()?;
            p.optimize.validate()?;
            p.filesystem
                .validate()
                .with_context(|| format!("{name}.filesystem"))?;
            p.sample
                .validate()
                .with_context(|| format!("{name}.sample"))?;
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

/// Parse CLI and setup sizes within the signed integer range of TOML profiles.
pub fn parse_bytes(input: &str) -> Result<u64> {
    let input = input.trim();
    let number = input.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let unit: u64 = match input[number.len()..].to_ascii_uppercase().as_str() {
        "" | "B" => 1,
        "K" | "KB" | "KIB" => 1 << 10,
        "M" | "MB" | "MIB" => 1 << 20,
        "G" | "GB" | "GIB" => 1 << 30,
        "T" | "TB" | "TIB" => 1 << 40,
        "P" | "PB" | "PIB" => 1 << 50,
        _ => bail!("Unknown size unit. Use B, K, M, G, T or P (K = KB = KiB)"),
    };
    let number = number.trim_end();
    let (whole, digits) = match number.split_once('.') {
        Some((whole, digits)) => {
            ensure!(
                !digits.is_empty() && digits.bytes().all(|d| d.is_ascii_digit()),
                "Expected decimal digits after the point, e.g. 1.5M"
            );
            (if whole.is_empty() { "0" } else { whole }, digits)
        }
        None => (number, ""),
    };
    let whole = whole
        .parse::<u64>()
        .context("Expected a size such as 1024, 10K or 1.5G")?;

    // Convert right to left: each step adds one digit's worth of units and
    // shifts the decimal point. No float rounding or unbounded powers of ten.
    let mut fraction = 0;
    for digit in digits.bytes().rev() {
        let scaled = u64::from(digit - b'0') * unit + fraction;
        ensure!(
            scaled.is_multiple_of(10),
            "Size must be a whole number of bytes"
        );
        fraction = scaled / 10;
    }
    whole
        .checked_mul(unit)
        .and_then(|n| n.checked_add(fraction))
        .filter(|&n| n <= i64::MAX as u64)
        .context("Size exceeds 9223372036854775807 bytes")
}

pub fn parse_sample_bytes(input: &str) -> Result<u32> {
    parse_bytes(input)?
        .try_into()
        .context("Sample size exceeds 64 MiB")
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

// v1 profiles originally selected the sampled exception with a boolean.
// Migrate only that key, before normal strict deserialization. Never silently
// pick a mode when both the old and new representations are present.
fn parse_settings(raw: &str) -> Result<Settings> {
    let mut root: toml::Table = toml::from_str(raw)?;
    fn migrate(profile: &mut toml::Value) -> Result<()> {
        if let Some(fields) = profile.as_table_mut()
            && let Some(old) = fields.remove("sampled")
        {
            ensure!(
                !fields.contains_key("tool"),
                "Use only one of tool and sampled"
            );
            let sampled = old.as_bool().context("sampled must be true or false")?;
            let tool = if sampled { Tool::Sampled } else { Tool::Hash };
            fields.insert("tool".into(), tool.id().into());
        }
        Ok(())
    }
    if let Some(last) = root.get_mut("last") {
        migrate(last)?;
    }
    if let Some(profiles) = root.get_mut("profiles").and_then(toml::Value::as_table_mut) {
        for (_, profile) in profiles.iter_mut() {
            migrate(profile)?;
        }
    }
    Ok(root.try_into()?)
}

#[derive(Clone)]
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
        // Clap waives `requires` when --tool or --strict conflicts with --sampled.
        ensure!(
            args.sampled || (args.sample_blocks.is_none() && args.sample_bytes.is_none()),
            "--sample-blocks and --sample-bytes require --sampled; use --sampled instead of --tool or --strict"
        );
        let read = || -> Result<(Settings, Option<String>)> {
            let raw = match fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    return Ok((Settings::default(), None));
                }
                Err(e) => return Err(e.into()),
            };
            let s = parse_settings(&raw)?;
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
        // Never silently carry the last dataset's sampling exception onto
        // unrelated CLI roots. A named profile is an explicit choice.
        if args.sampled {
            transient = true;
            current.tool = Tool::Sampled;
            if let Some(n) = args.sample_blocks {
                current.sample.blocks = n;
            }
            if let Some(m) = args.sample_bytes {
                current.sample.block_bytes = m;
            }
            current.sample.validate()?;
        } else if let Some(tool) = args.tool {
            transient = true;
            current.tool = tool;
        } else if transient && args.profile.is_none() {
            current.tool = Tool::Hash;
        }
        ensure!(
            current.tool != Tool::Sampled || !(args.strict || args.scan && settings.strict),
            "Strict verification requires full hashing; disable sampling or choose a full-hash profile"
        );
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
    fn byte_sizes_are_binary_and_exact() -> Result<()> {
        for (input, expected) in [
            ("0", 0),
            ("12345", 12345),
            ("42b", 42),
            ("10K", 10240),
            ("10kb", 10240),
            (" 10 kiB ", 10240),
            ("1.5m", 3 << 19),
            ("1G", 1 << 30),
            ("1.5GiB", 3 << 29),
            ("2Tb", 2 << 40),
            (".5P", 1 << 49),
            ("1PiB", 1 << 50),
            ("0.0009765625K", 1),
            ("9007199254740993B", 9007199254740993),
            ("9223372036854775807", i64::MAX as u64),
        ] {
            assert_eq!(parse_bytes(input)?, expected, "{input}");
        }
        for input in [
            "",
            "B",
            "1KIBB",
            "3Ki",
            "-5K",
            "1e2",
            "1.2.3G",
            "1.M",
            "0.1B",
            "1.1K",
            "1.00000000000000000001G",
            "8192P",
            "9223372036854775808",
            "18446744073709551615M",
            "18446744073709551616",
        ] {
            assert!(parse_bytes(input).is_err(), "{input}");
        }
        Ok(())
    }

    #[test]
    fn migrate_legacy_tool_and_honor_explicit_overrides() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("config.toml");
        fs::write(
            &path,
            "[last]\nsampled=true\n[profiles.old]\nsampled=false\n",
        )?;
        let open = |args: &[&str]| Config::open(&Cli::try_parse_from(args)?, path.clone());
        let mut old = open(&["kijanka"])?;
        assert_eq!(old.current.tool, Tool::Sampled);
        assert_eq!(old.settings.profiles["old"].tool, Tool::Hash);
        old.persist()?;
        assert_eq!(open(&["kijanka"])?.current.tool, Tool::Sampled);
        assert_eq!(
            open(&["kijanka", "--tool", "hash"])?.current.tool,
            Tool::Hash
        );
        assert_eq!(open(&["kijanka", "/new"])?.current.tool, Tool::Hash);
        assert!(open(&["kijanka", "--tool", "hash", "--sampled"]).is_err());
        assert!(open(&["kijanka", "--tool", "sampled", "--strict"]).is_err());
        assert!(open(&["kijanka", "--tool", "missing"]).is_err());
        fs::write(&path, "[last]\nsampled=true\ntool='hash'\n")?;
        assert!(open(&["kijanka"])?.warning.unwrap().contains("only one"));
        Ok(())
    }

    #[test]
    fn sampling_overrides_require_the_explicit_flag() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.toml");
        let open = |args: &[&str]| Config::open(&Cli::try_parse_from(args)?, path.clone());
        for (flag, value) in [("--sample-blocks", "1"), ("--sample-bytes", "2M")] {
            for prefix in [
                &[][..],
                &["--tool", "sampled"],
                &["--tool", "hash"],
                &["--strict"],
            ] {
                let args = [&["kijanka"][..], prefix, &[flag, value]].concat();
                let error = open(&args).err().expect("ignored sampling override");
                assert!(error.to_string().contains("--sampled"), "{args:?}: {error}");
            }
        }

        fs::write(
            &path,
            "[profiles.saved]\ntool='sampled'\n[profiles.saved.sample]\nblocks=7\nblock_bytes=512\n",
        )?;
        let saved = |args: &[&str]| open(&[&["kijanka", "--profile", "saved"][..], args].concat());
        assert!(saved(&["--sample-blocks", "1"]).is_err());
        let sample = saved(&["--tool", "sampled"])?.current.sample;
        assert_eq!((sample.blocks, sample.block_bytes), (7, 512));
        let sample = saved(&["--sampled", "--sample-blocks", "1"])?
            .current
            .sample;
        assert_eq!((sample.blocks, sample.block_bytes), (1, 512));
        let sample = saved(&["--sampled", "--sample-bytes", "2M"])?
            .current
            .sample;
        assert_eq!((sample.blocks, sample.block_bytes), (7, 2 << 20));
        Ok(())
    }

    #[test]
    fn sample_cli_is_explicit_and_bounded() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("config.toml");
        fs::write(&path, "version=1\n[profiles.old]\ninclude=['/data']\n")?;
        let old = Cli::parse_from(["kijanka", "--profile", "old"]);
        assert_eq!(Config::open(&old, path.clone())?.current.tool, Tool::Hash);
        let sample = Cli::parse_from([
            "kijanka",
            "--profile",
            "old",
            "--sampled",
            "--sample-blocks",
            "9",
            "--sample-bytes",
            "12345",
        ]);
        let mut c = Config::open(&sample, path.clone())?;
        assert!(c.current.tool == Tool::Sampled && c.transient);
        assert_eq!(c.current.sample.blocks, 9);
        assert_eq!(c.current.sample.block_bytes, 12345);
        c.persist()?;
        assert_eq!(Config::open(&old, path.clone())?.current.tool, Tool::Hash);
        assert!(Cli::try_parse_from(["kijanka", "--strict", "--sampled"]).is_err());
        assert!(Cli::try_parse_from(["kijanka", "--sample-blocks", "3"]).is_err());
        let with_size =
            |size| Cli::try_parse_from(["kijanka", "--sampled", "--sample-bytes", size]);
        assert_eq!(
            Config::open(&with_size("1.5mIb")?, path.clone())?
                .current
                .sample
                .block_bytes,
            1572864
        );
        assert!(Config::open(&with_size("64M")?, path.clone()).is_ok());
        for size in ["0", "65M"] {
            assert!(Config::open(&with_size(size)?, path.clone()).is_err());
        }
        assert!(with_size("4G").is_err());
        assert!(with_size("0.1B").is_err());
        assert!(Cli::try_parse_from(["kijanka", "--sampled", "--sample-blocks", "1K"]).is_err());
        Ok(())
    }
    #[test]
    fn contextual_bindings_conflict_only_in_their_panel() -> Result<()> {
        let mut settings = Settings::default();
        for name in [
            "setup_browse",
            "transfer_browse",
            "profile_new",
            "selection_apply",
        ] {
            settings.bindings.insert(name.into(), 'c');
        }
        settings.validate()?;
        for key in ['c', 'j', '?', ' ', '\n'] {
            settings.bindings.insert("setup_remove".into(), key);
            assert!(settings.validate().is_err(), "{key:?}");
        }
        Ok(())
    }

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
