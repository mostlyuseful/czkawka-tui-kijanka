//! Selection operates on native paths, never displayed row positions.
use crate::model::*;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local, NaiveDate, NaiveTime, Timelike};
use regex::{Regex, RegexBuilder};
use std::{
    cmp::Ordering,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

pub type Marks = HashSet<PathBuf>;
pub type Keepers = HashMap<usize, PathBuf>;

#[derive(Clone, Debug)]
pub enum Rule {
    Longest,
    Shortest,
    Biggest,
    Smallest,
    Newest,
    Oldest,
    Preferred,
    All,
    None,
    Invert,
    Custom(Criteria, bool),
}

/// The scope includes collapsed rows, but never expands an inode into its aliases.
/// Keeper suggestions cover the entire result, even outside the edit scope.
pub fn apply(
    results: &Results,
    marked: &Marks,
    visible: &Marks,
    rule: &Rule,
    preferred: Option<&Path>,
    protect: bool,
) -> Result<(Marks, Keepers)> {
    let custom = match rule {
        Rule::Custom(c, _) => Some(Matcher::compile(c)?),
        _ => None,
    };
    if matches!(rule, Rule::Preferred) {
        ensure!(
            preferred.is_some_and(Path::is_absolute),
            "Set an absolute preferred directory first"
        );
    }
    let rank = |a: &&Member, b: &&Member| {
        b.reference
            .cmp(&a.reference)
            .then_with(|| match rule {
                Rule::Longest => b.path.as_os_str().len().cmp(&a.path.as_os_str().len()),
                Rule::Shortest => a.path.as_os_str().len().cmp(&b.path.as_os_str().len()),
                Rule::Biggest => b.stamp.size.cmp(&a.stamp.size),
                Rule::Smallest => a.stamp.size.cmp(&b.stamp.size),
                Rule::Newest => b.stamp.mtime.cmp(&a.stamp.mtime),
                Rule::Oldest => a.stamp.mtime.cmp(&b.stamp.mtime),
                Rule::Preferred => {
                    let root = preferred.unwrap(); // checked above
                    b.path.starts_with(root).cmp(&a.path.starts_with(root))
                }
                _ => Ordering::Equal,
            })
            .then_with(|| a.path.cmp(&b.path))
    };
    let mut next = marked.clone();
    let mut keepers = Keepers::new();
    for (index, group) in results.groups.iter().enumerate() {
        let mut added = None;
        let mut preset = false;
        for file in &group.files {
            let path = &file.path;
            if file.reference {
                next.remove(path);
                continue;
            }
            if !visible.contains(path) {
                continue;
            }
            let select = match rule {
                Rule::None => false,
                Rule::Invert => !marked.contains(path),
                Rule::All => true,
                Rule::Custom(_, select) => {
                    if !custom.as_ref().unwrap().matches(file)? {
                        continue;
                    }
                    *select
                }
                _ => {
                    preset = true;
                    true
                }
            };
            if select {
                if next.insert(path.clone()) {
                    added = Some(added.map_or(file, |prev| std::cmp::min_by(prev, file, rank)));
                }
            } else {
                next.remove(path);
            }
        }
        if !results.evidence.tool().grouped() {
            continue;
        }
        // Presets may change the keeper among targeted files. Other edits only
        // withhold a *new* mark, never undo an unrelated or hidden selection.
        let survivor = group
            .files
            .iter()
            .filter(|f| !next.contains(&f.path) || (preset && visible.contains(&f.path)))
            .min_by(rank)
            .or(if protect { added } else { None });
        if let Some(file) = survivor {
            next.remove(&file.path);
            keepers.insert(index, file.path.clone());
        }
    }
    Ok((next, keepers))
}

/// Count an inode only if every link is known and removable. An incomplete
/// inode already supplies a survivor for the maximum-potential calculation.
fn estimate(group: &Group, selected: Option<&Marks>) -> u64 {
    let mut counts = HashMap::new();
    let mut seen = HashSet::new();
    for f in &group.files {
        if !seen.insert(&f.path) {
            continue;
        }
        let (stamp, count, removable) = counts.entry(f.stamp.id).or_insert((&f.stamp, 0u64, true));
        *count += 1;
        *removable &=
            !f.reference && selected.is_none_or(|m| m.contains(&f.path)) && **stamp == f.stamp;
    }
    let mut total = 0u64;
    let mut retain = u64::MAX;
    for (stamp, count, removable) in counts.into_values() {
        if removable && count == stamp.links {
            total = total.saturating_add(stamp.size);
            retain = retain.min(stamp.size);
        } else {
            retain = 0;
        }
    }
    if selected.is_none() {
        total.saturating_sub(retain)
    } else {
        total
    }
}

pub fn savings(group: &Group, marked: &Marks) -> u64 {
    estimate(group, Some(marked))
}

pub fn potential(group: &Group) -> u64 {
    estimate(group, None)
}

#[derive(Clone, Copy)]
enum Op {
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
}
impl Op {
    fn parse(value: &str) -> (Self, &str) {
        let value = value.trim();
        for (prefix, op) in [
            ("<=", Self::Le),
            (">=", Self::Ge),
            ("<", Self::Lt),
            (">", Self::Gt),
            ("=", Self::Eq),
        ] {
            if let Some(rest) = value.strip_prefix(prefix) {
                return (op, rest.trim_start());
            }
        }
        (Self::Eq, value)
    }
    fn test<T: Ord>(self, a: T, b: T) -> bool {
        match self {
            Self::Eq => a == b,
            Self::Lt => a < b,
            Self::Le => a <= b,
            Self::Gt => a > b,
            Self::Ge => a >= b,
        }
    }
}

struct DateFilter {
    op: Op,
    day: Option<NaiveDate>,
    clock: Option<NaiveTime>,
    minutes: bool,
}
impl DateFilter {
    fn parse(value: &str) -> Result<Self> {
        let (op, value) = Op::parse(value);
        let mut parts = value.split_whitespace();
        let first = parts.next().context("Enter a date or time")?;
        let (day, time) = if first.contains(':') {
            (None, Some(first))
        } else {
            ensure!(first.len() == 10, "Expected YYYY-MM-DD or DD-MM-YYYY");
            let date = NaiveDate::parse_from_str(
                first,
                if first.as_bytes()[4] == b'-' {
                    "%Y-%m-%d"
                } else {
                    "%d-%m-%Y"
                },
            )
            .context("Expected YYYY-MM-DD or DD-MM-YYYY")?;
            (Some(date), parts.next())
        };
        ensure!(parts.next().is_none(), "Unexpected text after date/time");
        let minutes = time.is_some_and(|s| s.matches(':').count() == 1);
        ensure!(
            time.is_none_or(|s| s.len() == if minutes { 5 } else { 8 }),
            "Expected local HH:MM or HH:MM:SS"
        );
        let clock = time
            .map(|s| NaiveTime::parse_from_str(s, if minutes { "%H:%M" } else { "%H:%M:%S" }))
            .transpose()
            .context("Expected local HH:MM or HH:MM:SS")?;
        Ok(Self {
            op,
            day,
            clock,
            minutes,
        })
    }
    fn matches(&self, seconds: i64) -> Result<bool> {
        // Compare wall-clock components at the precision the user specified.
        let local = DateTime::from_timestamp(seconds, 0)
            .context("Modification date out of range")?
            .with_timezone(&Local);
        let day = self.day.map(|_| local.date_naive());
        let time = self.clock.map(|_| {
            if self.minutes {
                local.time().with_second(0).unwrap()
            } else {
                local.time()
            }
        });
        Ok(self.op.test((day, time), (self.day, self.clock)))
    }
}

struct Matcher {
    text: Vec<(usize, Regex)>,
    size: Option<(Op, u64)>,
    date: Option<DateFilter>,
}
impl Matcher {
    fn compile(c: &Criteria) -> Result<Self> {
        ensure!(c.enabled.contains(&true), "Enable at least one criterion");
        let mut text = vec![];
        for (i, label) in ["full path", "filename", "directory"].iter().enumerate() {
            if !c.enabled[i] {
                continue;
            }
            let value = &c.values[i];
            ensure!(!value.is_empty(), "Empty {label} pattern");
            let pattern = if c.regex {
                value.clone()
            } else {
                let escaped = regex::escape(value)
                    .replace(r"\*", ".*")
                    .replace(r"\?", ".");
                format!(r"\A(?s:{escaped})\z")
            };
            let re = RegexBuilder::new(&pattern)
                .case_insensitive(!c.sensitive)
                .build()
                .map_err(|error| {
                    anyhow::anyhow!("Invalid {label} pattern: {}", clean(&error.to_string()))
                })?;
            text.push((i, re));
        }
        let size = if c.enabled[3] {
            let (op, value) = Op::parse(&c.values[3]);
            let kb: u64 = value
                .parse()
                .context("Expected a whole number of KB (1024 bytes)")?;
            Some((op, kb.checked_mul(1024).context("KB value too large")?))
        } else {
            None
        };
        let date = c.enabled[4]
            .then(|| DateFilter::parse(&c.values[4]))
            .transpose()?;
        Ok(Self { text, size, date })
    }
    fn matches(&self, file: &Member) -> Result<bool> {
        if self
            .size
            .is_some_and(|(op, bytes)| !op.test(file.stamp.size, bytes))
        {
            return Ok(false);
        }
        for (i, re) in &self.text {
            let value = match i {
                0 => file.path.to_str(),
                1 => file.path.file_name().and_then(|s| s.to_str()),
                _ => file.path.parent().and_then(Path::to_str),
            };
            // Never match a lossy replacement string against a native path.
            if !value.is_some_and(|s| re.is_match(s)) {
                return Ok(false);
            }
        }
        match &self.date {
            Some(filter) => filter.matches(file.stamp.mtime.0),
            None => Ok(true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn file(name: &str, ino: u64) -> Member {
        Member {
            path: name.into(),
            reference: false,
            stamp: Stamp {
                id: (1, ino),
                size: 2048,
                links: 1,
                mtime: (0, ino as i64),
                ctime: (0, 0),
            },
        }
    }
    fn fixture() -> Results {
        Results {
            groups: vec![Group {
                key: "a".into(),
                files: vec![file("/long/path", 2), file("/x", 1), file("/a/b", 3)],
            }],
            ..Results::default()
        }
    }
    fn paths(names: &[&str]) -> Marks {
        names.iter().map(PathBuf::from).collect()
    }
    fn all() -> Marks {
        paths(&["/x", "/a/b", "/long/path"])
    }

    #[test]
    fn presets_keep_deterministically_even_when_reordered() {
        let mut r = fixture();
        for (rule, expected) in [
            (Rule::Longest, "/long/path"),
            (Rule::Shortest, "/x"),
            (Rule::Biggest, "/a/b"),
            (Rule::Smallest, "/a/b"),
            (Rule::Newest, "/a/b"),
            (Rule::Oldest, "/x"),
            (Rule::Preferred, "/long/path"),
        ] {
            for _ in 0..2 {
                let (marks, keepers) =
                    apply(&r, &all(), &all(), &rule, Some(Path::new("/long")), false).unwrap();
                assert_eq!(keepers[&0], Path::new(expected));
                assert_eq!(marks, &all() - &paths(&[expected]));
                r.groups[0].files.reverse();
            }
        }
        assert!(apply(&r, &all(), &all(), &Rule::Preferred, None, true).is_err());
        r.groups[0].files[0].stamp.size = 10;
        r.groups[0].files[1].stamp.size = 4096;
        for (rule, expected) in [(Rule::Biggest, "/x"), (Rule::Smallest, "/long/path")] {
            assert_eq!(
                apply(&r, &Marks::new(), &all(), &rule, None, true)
                    .unwrap()
                    .1[&0],
                Path::new(expected)
            );
        }
    }

    #[test]
    fn scope_hidden_marks_keep_one_and_override() {
        let mut r = fixture();
        r.groups.push(Group {
            key: "b".into(),
            files: vec![file("/b", 4), file("/c", 5)],
        });
        let initial = paths(&["/a/b", "/c"]);
        let visible = paths(&["/long/path", "/x"]);
        let (safe, keepers) = apply(&r, &initial, &visible, &Rule::All, None, true).unwrap();
        assert_eq!(safe, paths(&["/a/b", "/c", "/x"]));
        assert_eq!(keepers[&0], Path::new("/long/path"));
        assert_eq!(keepers[&1], Path::new("/b"));
        let (full, keepers) = apply(&r, &initial, &visible, &Rule::All, None, false).unwrap();
        assert_eq!(full, &initial | &visible);
        assert!(!keepers.contains_key(&0));
        assert_eq!(
            apply(&r, &full, &visible, &Rule::None, None, true)
                .unwrap()
                .0,
            initial
        );
        assert_eq!(
            apply(&r, &safe, &visible, &Rule::Invert, None, true)
                .unwrap()
                .0,
            paths(&["/a/b", "/c", "/long/path"])
        );
        assert_eq!(
            apply(&r, &Marks::new(), &visible, &Rule::All, None, true)
                .unwrap()
                .0,
            visible
        );
    }

    #[test]
    fn reference_survives_even_with_override_and_stale_marks() {
        let mut r = fixture();
        r.groups[0].files[1].reference = true;
        for rule in [Rule::All, Rule::Longest] {
            let (marks, keepers) = apply(&r, &all(), &all(), &rule, None, false).unwrap();
            assert_eq!(marks, paths(&["/a/b", "/long/path"]));
            assert_eq!(keepers[&0], Path::new("/x"));
        }
        assert_eq!(potential(&r.groups[0]), 4096);
        assert_eq!(savings(&r.groups[0], &all()), 4096);
    }

    #[test]
    fn aliases_are_individual_paths_but_savings_are_per_device_and_inode() {
        let mut r = fixture();
        let g = &mut r.groups[0];
        g.files[0].stamp.links = 2;
        g.files[1].stamp = g.files[0].stamp.clone();
        g.files[2].stamp.id = (2, 2);
        assert_eq!(potential(g), 2048);
        assert_eq!(savings(g, &paths(&["/x"])), 0);
        assert_eq!(savings(g, &all()), 4096);
        let visible = paths(&["/x", "/a/b"]);
        assert_eq!(
            apply(&r, &Marks::new(), &visible, &Rule::All, None, true)
                .unwrap()
                .0,
            visible
        );
        let g = &mut r.groups[0];
        g.files[0].stamp.links = 3;
        g.files[1].stamp.links = 3;
        assert_eq!(savings(g, &all()), 2048);
        assert_eq!(potential(g), 2048);
        g.files[2].reference = true;
        assert_eq!(potential(g), 0);
    }

    #[test]
    fn custom_combines_all_fields_and_only_edits_matches() {
        let mut r = fixture();
        let f = &mut r.groups[0].files[0];
        f.stamp.mtime.0 = Local
            .with_ymd_and_hms(2024, 3, 5, 14, 23, 45)
            .single()
            .unwrap()
            .timestamp();
        let mut c = Criteria {
            enabled: [true; 5],
            values: ["/LONG/*", "p?th", "/long", ">= 2", "05-03-2024 14:23"].map(String::from),
            ..Criteria::default()
        };
        let initial = paths(&["/a/b"]);
        let run = |c: &Criteria, marks: &Marks, select| {
            apply(
                &r,
                marks,
                &all(),
                &Rule::Custom(c.clone(), select),
                None,
                true,
            )
            .unwrap()
            .0
        };
        let expected = paths(&["/a/b", "/long/path"]);
        assert_eq!(run(&c, &initial, true), expected);
        assert_eq!(run(&c, &expected, false), initial);
        for (i, miss) in ["/x", "no", "/", ">2", "<14:23:45"].into_iter().enumerate() {
            let mut other = c.clone();
            other.values[i] = miss.into();
            assert_eq!(run(&other, &initial, true), initial);
        }
        c.sensitive = true;
        assert_eq!(run(&c, &initial, true), initial);
        c.regex = true;
        c.values = ["long/", "^p.th$", "long$", "=2", "<=2024-03-05"].map(String::from);
        for date in [
            "<=2024-03-05",
            ">14:23:44",
            "=14:23",
            "14:23:45",
            "2024-03-05 14:23:45",
            "<06-03-2024",
        ] {
            c.values[4] = date.into();
            assert_eq!(run(&c, &initial, true), expected);
        }
        assert_eq!(
            run(&c, &paths(&["/x", "/a/b"]), true),
            paths(&["/x", "/a/b"])
        );
    }

    #[test]
    fn invalid_enabled_fields_fail_even_in_empty_scope() {
        let mut c = Criteria {
            regex: true,
            ..Criteria::default()
        };
        assert!(Matcher::compile(&c).is_err());
        for (field, bad) in [
            (0, "["),
            (1, ""),
            (2, "("),
            (3, "!=2"),
            (3, "18446744073709551615"),
            (4, "2023-02-29"),
            (4, "25:00"),
            (4, "12:20 extra"),
        ] {
            c.enabled = [false; 5];
            c.enabled[field] = true;
            c.values[field] = bad.into();
            assert!(
                apply(
                    &fixture(),
                    &all(),
                    &Marks::new(),
                    &Rule::Custom(c.clone(), true),
                    None,
                    true
                )
                .is_err()
            );
        }
        c.enabled = [false, true, false, false, false];
        c.values[1] = "^x$".into();
        assert!(
            Matcher::compile(&c)
                .unwrap()
                .matches(&file("/x", 1))
                .unwrap()
        );
    }
}
