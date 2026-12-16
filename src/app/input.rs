use super::*;

fn directories(path: &Path) -> Result<Vec<PathBuf>> {
    let mut entries = vec![];
    for item in fs::read_dir(path).with_context(|| format!("Cannot open {}", show(path)))? {
        let entry = item?;
        let kind = entry.file_type()?;
        if kind.is_dir() || (kind.is_symlink() && entry.path().is_dir()) {
            entries.push(entry.path());
        }
    }
    entries.sort();
    Ok(entries)
}
fn complete(value: String) -> Result<Outcome> {
    let p = Path::new(&value);
    let (parent, start) = if value.is_empty() || value.ends_with('/') {
        (p, "")
    } else {
        (
            p.parent().unwrap_or(p),
            p.file_name().and_then(|v| v.to_str()).unwrap_or_default(),
        )
    };
    let dir = config::absolute(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })?;
    let choices: Vec<_> = directories(&dir)?
        .into_iter()
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with(start))
        })
        .collect();
    let mut common = choices
        .first()
        .context("No matching subdirectory")?
        .to_str()
        .unwrap()
        .to_string();
    for path in &choices[1..] {
        while !path.to_str().unwrap().starts_with(&common) {
            common.pop();
        }
    }
    if choices.len() == 1 {
        common.push('/');
    }
    Ok(Outcome::Completed(common, choices))
}
fn offset(pos: usize, key: Key, limit: usize, step: usize) -> usize {
    match key {
        Key::Up | Key::Char('k') => pos.saturating_sub(1),
        Key::Down | Key::Char('j') => pos + 1,
        Key::Home => 0,
        Key::End => limit,
        Key::PageUp => pos.saturating_sub(step),
        Key::PageDown => pos.saturating_add(step),
        _ => pos,
    }
    .min(limit.saturating_sub(1))
}
impl App {
    fn browse(&mut self, field: Field, path: PathBuf) {
        self.start("Reading directory", JobKind::Read, move |_, _| {
            let path = path
                .canonicalize()
                .with_context(|| format!("Cannot open {}", show(&path)))?;
            let dirs = directories(&path)?;
            Ok(Outcome::Browse(Browser { field, path, dirs }))
        });
    }
    fn edit(&mut self, field: Field, value: String) {
        self.editor = Some(Editor {
            field,
            cursor: value.len(),
            original: value.clone(),
            value,
        });
    }
    fn field_changed(&mut self) {
        let Some(e) = &self.editor else {
            return;
        };
        match e.field {
            Field::Filter => {
                self.table.query.filter = e.value.clone();
                self.reindex();
            }
            Field::Criterion(_) => self.refresh_suggestion(),
            _ => (),
        }
    }
    pub fn paste(&mut self, text: &str) {
        if self.job.is_none()
            && let Some(e) = &mut self.editor
        {
            if text.chars().any(char::is_control) {
                self.note = "Control characters not accepted in input".into();
                return;
            }
            e.value.insert_str(e.cursor, text);
            e.cursor += text.len();
            self.field_changed();
        }
    }
    fn editor_key(&mut self, key: Key) -> Result<()> {
        let e = self.editor.as_mut().unwrap();
        let field = e.field;
        let before = e.value[..e.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let after = e.cursor + e.value[e.cursor..].chars().next().map_or(0, char::len_utf8);
        match key {
            Key::Tab if field.path() => {
                let value = e.value.clone();
                self.start("Completing path", JobKind::Read, move |_, _| {
                    complete(value)
                });
            }
            Key::Esc => {
                if field == Field::Filter {
                    self.table.query.filter = e.original.clone();
                    self.reindex();
                }
                self.editor = None;
                self.refresh_suggestion();
            }
            Key::Enter => {
                let value = e.value.clone();
                self.submit(field, &value)?;
                self.editor = None;
                self.refresh_suggestion();
            }
            Key::Left => e.cursor = before,
            Key::Right => e.cursor = after,
            Key::Home => e.cursor = 0,
            Key::End => e.cursor = e.value.len(),
            Key::Char(c) if !c.is_control() => {
                e.value.insert(e.cursor, c);
                e.cursor += c.len_utf8();
                self.field_changed();
            }
            Key::Backspace => {
                e.value.drain(before..e.cursor);
                e.cursor = before;
                self.field_changed();
            }
            Key::Delete => {
                e.value.drain(e.cursor..after);
                self.field_changed();
            }
            _ => (),
        }
        Ok(())
    }
    fn submit(&mut self, field: Field, value: &str) -> Result<()> {
        match field {
            Field::Root(r, i) => {
                let path = config::absolute(Path::new(value))?;
                let roots = self.role_mut(r);
                if let Some(i) = i {
                    roots[i] = path;
                } else {
                    roots.push(path);
                }
            }
            Field::Destination => self.transfer.dest = Some(config::absolute(Path::new(value))?),
            Field::Preferred => {
                self.config.current.preferred = if value.is_empty() {
                    None
                } else {
                    Some(config::absolute(Path::new(value))?)
                }
            }
            Field::Criterion(i) => {
                let c = &mut self.config.current.custom;
                c.values[i] = value.into();
                c.enabled[i] = !value.is_empty();
            }
            Field::Save => {
                config::valid_name(value)?;
                if self.config.settings.profiles.contains_key(value) {
                    self.ask(Confirm::Overwrite(value.into()));
                } else {
                    self.save_profile(value.into())?;
                }
            }
            Field::Rename => {
                config::valid_name(value)?;
                let old = self.selected_profile()?;
                ensure!(
                    !self.config.settings.profiles.contains_key(value),
                    "Name already taken"
                );
                let mut next = self.config.clone();
                let profiles = &mut next.settings.profiles;
                let p = profiles.remove(&old).unwrap();
                profiles.insert(value.into(), p);
                self.save_config(next, "Profile renamed")?;
            }
            Field::Filter => (),
            Field::Option(i) => {
                let p = &mut self.config.current;
                if i >= 43 {
                    match i {
                        46 => {
                            let mut opts = p.image;
                            opts.difference =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.image = opts;
                        }
                        51 => {
                            let mut opts = p.video;
                            opts.tolerance =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        52 => {
                            let mut opts = p.video;
                            opts.skip = value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        53 => {
                            let mut opts = p.video;
                            opts.seconds =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        54 => {
                            let mut opts = p.video;
                            opts.windows =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        56 => {
                            let mut opts = p.video;
                            opts.duration_pct =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        57 => {
                            let mut opts = p.video;
                            opts.window_pct =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        58 => {
                            let mut opts = p.video;
                            opts.subclip_pct =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        61 => {
                            let mut opts = p.video;
                            opts.coverage =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        62 => {
                            let mut opts = p.video;
                            opts.ratio = value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        63 => {
                            let mut opts = p.video;
                            opts.minimum =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        64 => {
                            let mut opts = p.video;
                            opts.difference =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        65 => {
                            let mut opts = p.video;
                            opts.tiles = value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        66 => {
                            let mut opts = p.video;
                            opts.percent =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.video = opts;
                        }
                        76 => {
                            let mut opts = p.music;
                            opts.segment =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.music = opts;
                        }
                        77 => {
                            let mut opts = p.music;
                            opts.difference =
                                value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.music = opts;
                        }
                        81 | 84 | 85 | 87..=91 => {
                            let mut opts = p.optimize;
                            let field = match i {
                                81 => &mut opts.quality,
                                84 => &mut opts.width,
                                85 => &mut opts.height,
                                87 => &mut opts.strength,
                                88 => &mut opts.threshold,
                                89 => &mut opts.coverage,
                                90 => &mut opts.samples,
                                _ => &mut opts.minimum,
                            };
                            *field = value.trim().parse().context("Expected a whole number")?;
                            opts.validate()?;
                            p.optimize = opts;
                        }
                        97 => p.optimize = p.optimize.parse_template(value)?,
                        94 | 95 => {
                            let list = value
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(String::from)
                                .collect();
                            if i == 94 {
                                p.ignored_tags = list;
                            } else {
                                p.excluded_codecs = list;
                            }
                        }
                        _ => bail!("Not an editable field"),
                    }
                } else if i == 41 {
                    p.inspection.allowed = value.into();
                } else if matches!(i, 20 | 22) {
                    let mut opts = p.filesystem.clone();
                    if i == 20 {
                        opts.limit = value.trim().parse().context("Expected a file count")?;
                    } else {
                        opts.suffixes = value
                            .split(',')
                            .map(|s| s.trim().to_ascii_lowercase())
                            .collect();
                    }
                    opts.validate()?;
                    p.filesystem = opts;
                } else if (5..=7).contains(&i) {
                    let list = value
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .collect();
                    match i {
                        5 => p.extensions = list,
                        6 => p.exclude_extensions = list,
                        _ => p.exclude_patterns = list,
                    }
                } else if matches!(i, 16 | 17) {
                    let mut sample = p.sample;
                    if i == 16 {
                        sample.blocks = value
                            .trim()
                            .parse()
                            .context("Expected a block count (1–4096)")?;
                    } else {
                        sample.block_bytes = config::parse_sample_bytes(value)?;
                    }
                    sample.validate()?;
                    p.sample = sample;
                } else {
                    let n = config::parse_bytes(value)?;
                    match i {
                        2 => {
                            ensure!(n > 0 && n <= p.max, "Expected 1..=maximum");
                            p.min = n;
                        }
                        3 => {
                            ensure!(n >= p.min, "Smaller than minimum");
                            p.max = n;
                        }
                        11 => p.cache_min = n,
                        12 => p.prehash_min = n,
                        _ => unreachable!(),
                    }
                }
            }
        }
        Ok(())
    }
    fn set_option(&mut self, i: usize) -> Result<()> {
        let p = &mut self.config.current;
        let value = match i {
            0 => {
                p.recursive = !p.recursive;
                return Ok(());
            }
            1 => {
                p.one_fs = !p.one_fs;
                return Ok(());
            }
            2 => p.min.to_string(),
            3 => p.max.to_string(),
            4 => {
                ensure!(p.tool != Tool::Sampled, "Sampling always uses BLAKE3");
                p.algorithm = match p.algorithm {
                    Algorithm::Blake3 => Algorithm::Xxh3,
                    Algorithm::Xxh3 => Algorithm::Crc32,
                    Algorithm::Crc32 => Algorithm::Blake3,
                };
                return Ok(());
            }
            5 => p.extensions.join(","),
            6 => p.exclude_extensions.join(","),
            7 => p.exclude_patterns.join(","),
            8 => {
                p.aliases = !p.aliases;
                self.table.query.aliases = p.aliases;
                self.reindex();
                return Ok(());
            }
            9 => {
                p.cache = !p.cache;
                return Ok(());
            }
            10 => {
                ensure!(
                    p.tool != Tool::Sampled,
                    "Prehash is only used for full scans"
                );
                p.prehash = !p.prehash;
                return Ok(());
            }
            11 => p.cache_min.to_string(),
            12 => p.prehash_min.to_string(),
            13 => p
                .preferred
                .as_deref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            14 => {
                ensure!(
                    !self.config.forced_strict,
                    "--strict overrides this setting"
                );
                self.config.settings.strict = !self.config.settings.strict;
                return Ok(());
            }
            15 => {
                let next = if p.tool == Tool::Sampled {
                    Tool::Hash
                } else {
                    Tool::Sampled
                };
                self.switch_tool(next)?;
                let row =
                    3 + self.roots().count() + self.options().iter().position(|&n| n == i).unwrap();
                self.panels.last_mut().unwrap().pos = row;
                return Ok(());
            }
            16 => p.sample.blocks.to_string(),
            17 => p.sample.block_bytes.to_string(),
            18 => {
                let v = &mut self.config.settings.protocol;
                let list = config::PROTOCOLS;
                *v = list[(list.iter().position(|k| k == v).unwrap() + 1) % list.len()].into();
                return Ok(());
            }
            19 => return self.command("scan"),
            20 => p.filesystem.limit.to_string(),
            21 => {
                p.filesystem.smallest = !p.filesystem.smallest;
                return Ok(());
            }
            22 => p.filesystem.suffixes.join(","),
            23 => {
                p.filesystem.nulls = !p.filesystem.nulls;
                return Ok(());
            }
            24 => {
                p.filesystem.non_graphic = !p.filesystem.non_graphic;
                return Ok(());
            }
            25 => {
                p.case_sensitive_names = !p.case_sensitive_names;
                return Ok(());
            }
            26 => {
                p.match_size_with_name = !p.match_size_with_name;
                return Ok(());
            }
            41 => p.inspection.allowed.clone(),
            27..=42 => {
                let setting = match i {
                    27 => &mut p.inspection.pdf,
                    28 => &mut p.inspection.audio,
                    29 => &mut p.inspection.image,
                    30 => &mut p.inspection.archive,
                    31 => &mut p.inspection.font,
                    32 => &mut p.inspection.markup,
                    33 => &mut p.inspection.video_probe,
                    34 => &mut p.inspection.video_decode,
                    35 => &mut p.inspection.no_extension,
                    36 => &mut p.inspection.lower_extension,
                    37 => &mut p.inspection.emoji,
                    38 => &mut p.inspection.trim,
                    39 => &mut p.inspection.ascii,
                    40 => &mut p.inspection.restrict,
                    42 => &mut p.inspection.repeated,
                    _ => unreachable!(),
                };
                *setting = !*setting;
                return Ok(());
            }
            43 => {
                p.image.algorithm = (p.image.algorithm + 1) % 6;
                return Ok(());
            }
            44 => {
                p.image.filter = (p.image.filter + 1) % 5;
                return Ok(());
            }
            45 => {
                p.image.size = (p.image.size + 1) % 4;
                return Ok(());
            }
            46 => p.image.difference.to_string(),
            47 => {
                p.image.geometry = (p.image.geometry + 1) % 3;
                return Ok(());
            }
            48 => {
                p.image.exclude_size = !p.image.exclude_size;
                return Ok(());
            }
            49 => {
                p.image.exclude_resolution = !p.image.exclude_resolution;
                return Ok(());
            }
            50 => {
                p.video.audio = !p.video.audio;
                return Ok(());
            }
            51 => p.video.tolerance.to_string(),
            52 => p.video.skip.to_string(),
            53 => p.video.seconds.to_string(),
            54 => p.video.windows.to_string(),
            55 => {
                p.video.crop = !p.video.crop;
                return Ok(());
            }
            56 => p.video.duration_pct.to_string(),
            57 => p.video.window_pct.to_string(),
            58 => p.video.subclip_pct.to_string(),
            59 => {
                p.video.exclude_size = !p.video.exclude_size;
                return Ok(());
            }
            60 => {
                p.video.exclude_resolution = !p.video.exclude_resolution;
                return Ok(());
            }
            61 => p.video.coverage.to_string(),
            62 => p.video.ratio.to_string(),
            63 => p.video.minimum.to_string(),
            64 => p.video.difference.to_string(),
            65 => p.video.tiles.to_string(),
            66 => p.video.percent.to_string(),
            67 => {
                p.music.audio = !p.music.audio;
                return Ok(());
            }
            68 => {
                p.music.title = !p.music.title;
                return Ok(());
            }
            69 => {
                p.music.artist = !p.music.artist;
                return Ok(());
            }
            70 => {
                p.music.year = !p.music.year;
                return Ok(());
            }
            71 => {
                p.music.length = !p.music.length;
                return Ok(());
            }
            72 => {
                p.music.genre = !p.music.genre;
                return Ok(());
            }
            73 => {
                p.music.bitrate = !p.music.bitrate;
                return Ok(());
            }
            74 => {
                p.music.approximate = !p.music.approximate;
                return Ok(());
            }
            75 => {
                p.music.similar_titles = !p.music.similar_titles;
                return Ok(());
            }
            76 => p.music.segment.to_string(),
            77 => p.music.difference.to_string(),
            78 => {
                p.optimize.mode = (p.optimize.mode + 1) % 3;
                return Ok(());
            }
            79 => {
                p.optimize.codec = (p.optimize.codec + 1) % 4;
                return Ok(());
            }
            80 => {
                p.optimize.encoder = (p.optimize.encoder + 1) % 6;
                return Ok(());
            }
            81 => p.optimize.quality.to_string(),
            82 => {
                p.optimize.smaller = !p.optimize.smaller;
                return Ok(());
            }
            83 => {
                p.optimize.resize = !p.optimize.resize;
                return Ok(());
            }
            84 => p.optimize.width.to_string(),
            85 => p.optimize.height.to_string(),
            86 => {
                p.optimize.denoise = !p.optimize.denoise;
                return Ok(());
            }
            87 => p.optimize.strength.to_string(),
            88 => p.optimize.threshold.to_string(),
            89 => p.optimize.coverage.to_string(),
            90 => p.optimize.samples.to_string(),
            91 => p.optimize.minimum.to_string(),
            92 => {
                p.optimize.replace = !p.optimize.replace;
                return Ok(());
            }
            93 => {
                p.exif.replace = !p.exif.replace;
                return Ok(());
            }
            94 => p.ignored_tags.join(","),
            95 => p.excluded_codecs.join(","),
            96 => {
                p.optimize.crop_auto = !p.optimize.crop_auto;
                return Ok(());
            }
            97 => {
                ensure!(
                    p.optimize.encoder == 0,
                    "Select Software to edit the FFmpeg template"
                );
                p.optimize.template()
            }
            _ => bail!("Unknown option"),
        };
        self.edit(
            if i == 13 {
                Field::Preferred
            } else {
                Field::Option(i)
            },
            value,
        );
        Ok(())
    }
    fn settings_key(&mut self, k: Key) -> Result<()> {
        let pos = self.pos();
        let root = self.root();
        let opt = self.options()[pos.saturating_sub(3 + self.roots().count())];
        let chosen = if pos < 3 {
            Some(Field::Root(pos, None))
        } else if let Some((r, i, _)) = root {
            Some(Field::Root(r, Some(i)))
        } else if opt == 13 {
            Some(Field::Preferred)
        } else {
            None
        };
        match k {
            Key::Char(c) if c == self.config.settings.key("setup_browse") => {
                let field = chosen.context("Highlight a directory row")?;
                self.browse(
                    field,
                    root.map(|v| v.2).unwrap_or_else(|| PathBuf::from(".")),
                );
            }
            _ if k == Key::Delete || k == Key::Char(self.config.settings.key("setup_remove")) => {
                let (r, i, _) = root.context("Choose a directory to remove")?;
                self.role_mut(r).remove(i);
            }
            Key::Char(c) if c == self.config.settings.key("setup_role") => {
                let (r, i, _) = root.context("Choose a directory to change its role")?;
                let path = self.role_mut(r).remove(i);
                let new = (r + 1) % 3;
                self.role_mut(new).push(path);
                let at = self.roots().take_while(|(role, _, _)| *role <= new).count() + 2;
                self.panels.last_mut().unwrap().pos = at;
            }
            Key::Char(c) if c == self.config.settings.key("setup_scan") => self.command("scan")?,
            Key::Enter | Key::Char(' ') => {
                if let Some(field @ Field::Root(..)) = chosen {
                    self.edit(
                        field,
                        root.map_or_else(String::new, |v| v.2.to_string_lossy().into_owned()),
                    );
                } else {
                    self.set_option(opt)?;
                }
            }
            _ => (),
        }
        Ok(())
    }
    fn panel_key(&mut self, k: Key) -> Result<()> {
        let page = self.page().unwrap();
        let pos = self.pos();
        let enter = k == Key::Enter;
        if page == Page::Confirm {
            // A repeated Y from the review screen cannot approve losing the last copy.
            if k == Key::Char(self.confirmation_key()) {
                return self.confirm();
            }
            self.back();
            return Ok(());
        }
        if k == Key::Esc {
            self.back();
            return Ok(());
        }
        let bindings = &self.config.settings;
        if matches!(
            page,
            Page::Settings | Page::Profiles | Page::Transfer | Page::Rules | Page::Custom
        ) && k == Key::Char(bindings.key("help"))
        {
            self.open(Page::PanelHelp);
            return Ok(());
        }
        if page == Page::Palette
            && let Key::Char(_) | Key::Backspace = k
        {
            if let Key::Char(c) = k {
                self.palette.push(c);
            } else {
                self.palette.pop();
            }
            self.panels.last_mut().unwrap().pos = 0;
            return Ok(());
        }
        let next = offset(pos, k, self.count(), self.page_size);
        if next != pos {
            self.panels.last_mut().unwrap().pos = next;
            if page == Page::Rules {
                self.refresh_suggestion();
            }
            return Ok(());
        }
        if matches!(k, Key::Left | Key::Right | Key::Char('h' | 'l')) {
            let x = &mut self.panels.last_mut().unwrap().horizontal;
            *x = if matches!(k, Key::Left | Key::Char('h')) {
                x.saturating_sub(16)
            } else {
                x.saturating_add(16)
            };
            return Ok(());
        }
        let toggle = enter || k == Key::Char(' ');
        match page {
            Page::Settings => self.settings_key(k)?,
            Page::Preflight if enter => {
                if self.table.selection.marked.is_empty() {
                    self.begin_scan();
                } else {
                    self.ask(Confirm::Scan);
                }
            }
            Page::Browser if toggle => {
                let b = self.browser.as_ref().unwrap();
                let field = b.field;
                if pos == 0 || k == Key::Char(' ') {
                    let selected = match pos {
                        0 => b.path.as_path(),
                        1 => b.path.parent().unwrap_or(&b.path),
                        _ => &b.dirs[pos - 2],
                    };
                    let path = selected
                        .to_str()
                        .context("Only UTF-8 paths can be saved")?
                        .to_owned();
                    self.back();
                    self.submit(field, &path)?;
                } else {
                    let path = if pos == 1 {
                        b.path.parent().unwrap_or(&b.path).into()
                    } else {
                        b.dirs[pos - 2].clone()
                    };
                    self.browse(field, path);
                }
            }
            Page::Profiles => match k {
                Key::Enter if pos > 0 => {
                    let name = self.selected_profile()?;
                    self.config.current = self.config.settings.profiles[&name].clone();
                    self.config.transient = false;
                    self.workspace();
                    self.reset_results();
                    self.note = format!("Loaded {name} · scan to review");
                }
                _ if enter || k == Key::Char(bindings.key("profile_new")) => {
                    self.edit(Field::Save, String::new())
                }
                Key::Char(c) if c == bindings.key("profile_overwrite") => {
                    self.ask(Confirm::Overwrite(self.selected_profile()?))
                }
                Key::Char(c) if c == bindings.key("profile_rename") => {
                    self.edit(Field::Rename, self.selected_profile()?)
                }
                Key::Char(c) if c == bindings.key("profile_delete") => {
                    self.ask(Confirm::Delete(self.selected_profile()?))
                }
                _ => (),
            },
            Page::Custom | Page::Rules => match k {
                Key::Char(c)
                    if self.config.current.tool.grouped()
                        && c == bindings.key("selection_scope") =>
                {
                    self.scope = if self.scope.is_some() {
                        None
                    } else {
                        Some(self.table.row().context("No group in view")?.0)
                    };
                    self.refresh_suggestion();
                }
                Key::Char(c)
                    if self.command_available("selection_override")
                        && c == bindings.key("selection_override") =>
                {
                    if self.protect {
                        self.ask(Confirm::Override);
                    } else {
                        self.protect = true;
                        self.refresh_suggestion();
                    }
                }
                Key::Enter if page == Page::Rules && pos == self.presets().len() => {
                    self.open(Page::Custom);
                    self.refresh_suggestion();
                }
                Key::Enter if page == Page::Rules || pos == 9 => self.apply()?,
                Key::Char(c) if c == bindings.key("selection_apply") => self.apply()?,
                Key::Enter if pos < 5 => self.edit(
                    Field::Criterion(pos),
                    self.config.current.custom.values[pos].clone(),
                ),
                _ if toggle && page == Page::Custom => {
                    let c = &mut self.config.current.custom;
                    match pos {
                        0..=4 => c.enabled[pos] = !c.enabled[pos],
                        5 => c.regex = !c.regex,
                        6 => c.sensitive = !c.sensitive,
                        7 => c.remember = !c.remember,
                        8 => self.selecting = !self.selecting,
                        _ => (),
                    }
                    self.refresh_suggestion();
                }
                _ => (),
            },
            Page::Actions if enter => self.operation(self.config.current.tool.operations()[pos])?,
            Page::Transfer => {
                let t = &mut self.transfer;
                match (k, pos) {
                    (Key::Char(c), _) if c == bindings.key("transfer_browse") => {
                        self.browse(Field::Destination, ".".into())
                    }
                    (_, 0) if enter => {
                        let value = t
                            .dest
                            .as_ref()
                            .map(|p| p.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        self.edit(Field::Destination, value);
                    }
                    (_, 1) if toggle => t.copy = !t.copy,
                    (_, 2) if toggle => t.preserve = !t.preserve,
                    (_, 3) if toggle => t.rename = !t.rename,
                    (_, 4) if enter => {
                        let action = Action::Transfer {
                            dest: t.dest.clone().context("Set destination")?,
                            copy: t.copy,
                            preserve: t.preserve,
                            rename: t.rename,
                        };
                        self.plan(action)?
                    }
                    _ => (),
                }
            }
            Page::Review if k == Key::Char('Y') => {
                if self.plan.as_ref().unwrap().requires_media_consent() {
                    self.ask(Confirm::MediaRisk);
                } else if self.plan.as_ref().unwrap().requires_sample_consent() {
                    self.ask(Confirm::SampleRisk);
                } else {
                    self.confirm_link_or_execute();
                }
            }
            Page::Palette | Page::Help if enter => {
                let cmd = self
                    .palette_entries()
                    .get(pos)
                    .context("No matching command")?
                    .0;
                self.back();
                match cmd {
                    Command::Workspace(id) => self.command(id)?,
                    Command::Preset(i, _) => {
                        self.command("select")?;
                        self.panels.last_mut().unwrap().pos = i;
                        self.refresh_suggestion();
                    }
                    Command::Custom => {
                        self.command("select")?;
                        self.open(Page::Custom);
                        self.refresh_suggestion();
                    }
                    Command::Switch(tool) => self.switch_tool(tool)?,
                    Command::Operation(op, id) => {
                        self.operation(op)?;
                        if op == Operation::Transfer {
                            self.transfer.copy = id == "copy";
                        }
                    }
                }
            }
            _ => (),
        }
        Ok(())
    }
    fn operation(&mut self, op: Operation) -> Result<()> {
        ensure!(
            self.job.is_none() && !self.waiting(),
            "Wait for the current job"
        );
        ensure!(
            self.config.current.tool.operations().contains(&op),
            "Unavailable for this tool"
        );
        ensure!(!self.table.selection.marked.is_empty(), "Mark files first");
        match op {
            Operation::Trash => self.plan(Action::Trash)?,
            Operation::Delete => self.plan(Action::Delete)?,
            Operation::Rename => self.plan(Action::Rename)?,
            Operation::Optimize => self.plan(Action::Optimize)?,
            Operation::CleanExif => self.plan(Action::CleanExif)?,
            Operation::Hardlink => self.plan(Action::Hardlink)?,
            Operation::Symlink => self.plan(Action::Symlink)?,
            Operation::Transfer => self.open(Page::Transfer),
        }
        Ok(())
    }
    fn command(&mut self, cmd: &str) -> Result<()> {
        ensure!(self.command_available(cmd), "Unavailable for this tool");
        match cmd {
            "quit" => {
                if self.saving() {
                    self.quitting = true;
                } else if self.job.is_some() {
                    self.ask(Confirm::Quit);
                } else {
                    self.done = true;
                }
            }
            "cancel" => {
                ensure!(!self.saving(), "Wait for the profile write");
                if let Some(j) = &self.job {
                    j.stop.store(true, Ordering::Relaxed);
                }
            }
            "help" | "palette" => {
                self.palette.clear();
                self.open(if cmd == "help" {
                    Page::Help
                } else {
                    Page::Palette
                });
            }
            "report" => self.open(Page::Report),
            "sidebar" => {
                self.sidebar = !(self.sidebar
                    && (self.width >= 110 || self.force_sidebar || self.focus == Focus::Tools));
                self.force_sidebar = self.sidebar && self.width < 110;
                self.focus = Focus::Results;
            }
            "preview" => {
                self.preview = !(self.preview
                    && (self.width >= 100 || self.force_preview || self.focus == Focus::Preview));
                self.force_preview = self.preview && self.width < 100;
                self.focus = Focus::Results;
                self.full = None;
            }
            "full" => {
                self.focus = Focus::Results;
                self.full = if self.full == Some(Full::Results) {
                    None
                } else {
                    Some(Full::Results)
                }
            }
            "image" => {
                self.focus = Focus::Results;
                self.full = if self.full == Some(Full::Preview) {
                    None
                } else {
                    Some(Full::Preview)
                }
            }
            _ if self.job.is_some() => bail!("Job active · scan settings and operations locked"),
            "scan" => {
                ensure!(
                    self.config.current.tool != Tool::Sampled || !self.config.strict(),
                    "Strict validation requires full hashing. Disable sampling or strict mode."
                );
                ensure!(
                    !self.config.current.include.is_empty(),
                    "Add an included directory first"
                );
                self.prepare_scan(false);
            }
            "settings" => self.open(Page::Settings),
            "filter" => self.edit(Field::Filter, self.table.query.filter.clone()),
            _ if self.waiting() => bail!("Updating view…"),
            "profiles" => {
                ensure!(
                    self.table.selection.marked.is_empty(),
                    "Clear marks before switching profiles"
                );
                self.open(Page::Profiles);
            }
            "select" => {
                ensure!(!self.table.rows.is_empty(), "No matching files");
                self.scope = None;
                self.protect = true;
                self.selecting = true;
                self.open(Page::Rules);
                self.refresh_suggestion();
            }
            "actions" => {
                ensure!(!self.table.selection.marked.is_empty(), "Mark files first");
                self.open(Page::Actions);
            }
            "trash" => return self.operation(Operation::Trash),
            "groups" => {
                self.table.query.groups = (self.table.query.groups + 1) % 3;
                self.reindex();
            }
            "files" => {
                self.table.query.files = (self.table.query.files + 1)
                    % if self.config.current.tool.grouped() {
                        3
                    } else {
                        5
                    };
                self.reindex();
            }
            "aliases" => {
                self.table.query.aliases = !self.table.query.aliases;
                self.reindex();
            }
            "next" | "previous" => self.table.jump(cmd == "next"),
            "mark" => self.table.toggle()?,
            "keeper" => self.table.set_keeper()?,
            "details" => {
                ensure!(self.table.member().is_some(), "Highlight a file");
                self.open(Page::Details);
            }
            _ => (),
        }
        Ok(())
    }
    fn handle(&mut self, key: KeyEvent) -> Result<()> {
        let k = key.code;
        if self.quitting
            || self.too_small && k != Key::Esc && !key.modifiers.contains(KeyModifiers::CONTROL)
        {
            return Ok(());
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if k == Key::Char('c') {
                if self.saving() {
                    self.command("quit")?;
                } else if self.job.is_some() {
                    self.command("cancel")?;
                } else if self.page().is_none() && self.editor.is_none() {
                    self.command("quit")?;
                }
            }
            return Ok(());
        }
        if self.job.is_some()
            && (self.editor.is_some()
                || matches!(
                    self.page(),
                    Some(Page::Settings | Page::Transfer | Page::Browser | Page::Actions)
                ))
        {
            if k == Key::Esc {
                self.command("cancel")?;
            }
            return Ok(());
        }
        if self.editor.is_some() {
            return self.editor_key(k);
        }
        if self.page().is_some() {
            return self.panel_key(k);
        }
        match k {
            Key::Tab | Key::BackTab => {
                let mut panes = vec![Focus::Results];
                if self.preview && self.command_available("preview") {
                    panes.push(Focus::Preview);
                }
                if self.sidebar {
                    panes.push(Focus::Tools);
                }
                let pos = panes.iter().position(|&p| p == self.focus).unwrap_or(0);
                self.focus =
                    panes[(pos + if k == Key::Tab { 1 } else { panes.len() - 1 }) % panes.len()];
                self.full = None;
            }
            Key::Esc => {
                if self.full.take().is_none() {
                    self.focus = Focus::Results;
                    if self.job.is_none() && !self.table.query.filter.is_empty() {
                        self.table.query.filter.clear();
                        self.reindex();
                    }
                }
            }
            Key::Enter if self.focus == Focus::Tools => {
                self.switch_tool(Tool::all()[self.tool_cursor])?
            }
            Key::Enter if self.focus == Focus::Preview => self.command("image")?,
            Key::Enter => self.table.fold(None),
            Key::Left | Key::Char('h') => self.table.fold(Some(true)),
            Key::Right | Key::Char('l') => self.table.fold(Some(false)),
            Key::Char(c) if self.config.settings.command(c).is_some() => {
                self.command(self.config.settings.command(c).unwrap())?
            }
            _ if self.focus == Focus::Tools => {
                self.tool_cursor = offset(self.tool_cursor, k, Tool::all().len(), self.page_size)
            }
            _ => {
                self.table.cursor =
                    offset(self.table.cursor, k, self.table.rows.len(), self.page_size)
            }
        }
        Ok(())
    }
    pub fn key(&mut self, k: KeyEvent) {
        // Keep the batch summary on returning to the workspace. Otherwise
        // the user sees it only while the report obscures the surviving rows.
        if !(k.code == Key::Esc && self.page() == Some(Page::Report)) {
            self.note.clear();
        }
        if let Err(e) = self.handle(k) {
            self.note = clean(&format!("{e:#}"));
        }
    }
}
