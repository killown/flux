//! New names for several files at once.

use chrono::{DateTime, Local};
use regex::{NoExpand, Regex, RegexBuilder};
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Longest name Linux file systems take, in bytes.
const MAX_NAME: usize = 255;

pub const DATE_FORMATS: [&str; 4] = ["%Y-%m-%d", "%Y%m%d", "%d-%m-%Y", "%Y-%m-%d %H.%M"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameRule {
    Replace {
        find: String,
        with: String,
        match_case: bool,
        regex: bool,
    },
    /// Builds the name from `{name}`, `{n}` and `{date}`.
    Template {
        text: String,
        start: usize,
        digits: usize,
        date_format: &'static str,
    },
    /// A name without extension for each file. `None` keeps the old one, and a name that
    /// is not free gets a number after `separator`.
    Names {
        names: Vec<Option<String>>,
        separator: char,
    },
}

#[derive(Debug, Clone)]
pub struct RenameItem {
    pub path: PathBuf,
    pub is_dir: bool,
    /// Seconds since the epoch.
    pub modified: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Invalid,
    TooLong,
    /// Another file of the batch gets the same name.
    Twice,
    /// A file outside the batch has the name.
    Taken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePlan {
    pub old: String,
    pub new: String,
    pub problem: Option<NameProblem>,
}

impl RenamePlan {
    pub fn changes(&self) -> bool {
        self.old != self.new
    }
}

/// Splits off the extension, dot included. `.tar.gz` and the like stay whole.
pub fn split_extension(name: &str, is_dir: bool) -> (&str, &str) {
    let dot = name.rfind('.').filter(|&dot| dot > 0 && !is_dir);
    let Some(dot) = dot else {
        return (name, "");
    };
    let stem = &name[..dot];
    let end = match stem.strip_suffix(".tar") {
        Some(rest) if !rest.is_empty() => rest.len(),
        _ => dot,
    };
    name.split_at(end)
}

/// Plans a new name for every item, in order. `taken` has the names in each folder.
/// Fails when the rule holds an invalid regular expression.
pub fn plan_names(
    items: &[RenameItem],
    rule: &RenameRule,
    taken: &HashMap<PathBuf, HashSet<OsString>>,
) -> Result<Vec<RenamePlan>, regex::Error> {
    let pattern = match rule {
        RenameRule::Replace {
            find,
            match_case,
            regex,
            ..
        } if !find.is_empty() => {
            let source = if *regex {
                find.clone()
            } else {
                regex::escape(find)
            };
            let built = RegexBuilder::new(&source)
                .case_insensitive(!match_case)
                .build()?;
            Some(built)
        }
        _ => None,
    };

    let mut plans: Vec<RenamePlan> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let old = file_name(&item.path);
            let (stem, extension) = split_extension(&old, item.is_dir);
            let new_stem = new_stem(rule, pattern.as_ref(), item, stem, i);
            let new = format!("{new_stem}{extension}");
            let problem = if new == old {
                None
            } else {
                name_problem(&new_stem, &new)
            };
            RenamePlan { old, new, problem }
        })
        .collect();

    if let RenameRule::Names { separator, .. } = rule {
        number_used_names(items, &mut plans, taken, *separator);
    }

    let mut uses: HashMap<(&Path, String), usize> = HashMap::new();
    for (item, plan) in items.iter().zip(&plans) {
        *uses.entry((folder(item), plan.new.clone())).or_default() += 1;
    }
    let batch: HashSet<&Path> = items.iter().map(|item| item.path.as_path()).collect();
    for (item, plan) in items.iter().zip(&mut plans) {
        if plan.problem.is_some() || !plan.changes() {
            continue;
        }
        let dir = folder(item);
        if uses[&(dir, plan.new.clone())] > 1 {
            plan.problem = Some(NameProblem::Twice);
        } else if !batch.contains(dir.join(&plan.new).as_path())
            && taken
                .get(dir)
                .is_some_and(|names| names.contains(std::ffi::OsStr::new(&plan.new)))
        {
            plan.problem = Some(NameProblem::Taken);
        }
    }
    Ok(plans)
}

/// Counts up names that another file has or gets.
fn number_used_names(
    items: &[RenameItem],
    plans: &mut [RenamePlan],
    taken: &HashMap<PathBuf, HashSet<OsString>>,
    separator: char,
) {
    let mut used: HashSet<PathBuf> = taken
        .iter()
        .flat_map(|(dir, names)| names.iter().map(move |name| dir.join(name)))
        .collect();
    let renamed = |plan: &RenamePlan| plan.changes() && plan.problem.is_none();
    for (item, _) in items.iter().zip(&*plans).filter(|(_, plan)| renamed(plan)) {
        used.remove(&item.path);
    }
    for (item, plan) in items.iter().zip(plans).filter(|(_, plan)| renamed(plan)) {
        let (stem, extension) = split_extension(&plan.new, item.is_dir);
        let (stem, extension) = (stem.to_string(), extension.to_string());
        let mut number = 1;
        while !used.insert(folder(item).join(&plan.new)) {
            number += 1;
            plan.new = format!("{stem}{separator}{number}{extension}");
        }
    }
}

fn new_stem(
    rule: &RenameRule,
    pattern: Option<&Regex>,
    item: &RenameItem,
    stem: &str,
    index: usize,
) -> String {
    match rule {
        RenameRule::Replace { with, regex, .. } => match pattern {
            None => stem.to_string(),
            Some(pattern) if *regex => pattern.replace_all(stem, with.as_str()).into_owned(),
            Some(pattern) => pattern.replace_all(stem, NoExpand(with)).into_owned(),
        },
        RenameRule::Template {
            text,
            start,
            digits,
            date_format,
        } => fill_template(text, |field| match field {
            "name" => Some(stem.to_string()),
            "n" => Some(format!("{:0digits$}", start + index)),
            "date" => {
                let time = DateTime::from_timestamp(item.modified, 0)?.with_timezone(&Local);
                Some(time.format(date_format).to_string())
            }
            _ => None,
        }),
        RenameRule::Names { names, .. } => match names.get(index) {
            Some(Some(name)) => name.clone(),
            _ => stem.to_string(),
        },
    }
}

/// Replaces every known `{field}` once, so a file name with braces is left alone.
fn fill_template(text: &str, value: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let field = rest.find('}').and_then(|close| {
            let filled = value(&rest[1..close])?;
            Some((filled, close + 1))
        });
        let (filled, used) = field.unwrap_or_else(|| ("{".to_string(), 1));
        out.push_str(&filled);
        rest = &rest[used..];
    }
    out + rest
}

fn name_problem(stem: &str, name: &str) -> Option<NameProblem> {
    if stem.trim().is_empty() {
        Some(NameProblem::Empty)
    } else if name.contains(['/', '\0']) || name == "." || name == ".." {
        Some(NameProblem::Invalid)
    } else if name.len() > MAX_NAME {
        Some(NameProblem::TooLong)
    } else {
        None
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn folder(item: &RenameItem) -> &Path {
    item.path.parent().unwrap_or(Path::new("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(names: &[&str]) -> Vec<RenameItem> {
        let item = |name: &&str| RenameItem {
            path: Path::new("/d").join(name),
            is_dir: false,
            modified: 0,
        };
        names.iter().map(item).collect()
    }

    fn plan(names: &[&str], rule: &RenameRule, others: &[&str]) -> Vec<RenamePlan> {
        let all = names.iter().chain(others).map(OsString::from).collect();
        plan_names(&items(names), rule, &HashMap::from([("/d".into(), all)])).unwrap()
    }

    fn new_names(plans: &[RenamePlan]) -> Vec<&str> {
        plans.iter().map(|p| p.new.as_str()).collect()
    }

    fn replace(find: &str, with: &str) -> RenameRule {
        RenameRule::Replace {
            find: find.into(),
            with: with.into(),
            match_case: false,
            regex: false,
        }
    }

    fn template(text: &str) -> RenameRule {
        RenameRule::Template {
            text: text.into(),
            start: 9,
            digits: 2,
            date_format: DATE_FORMATS[0],
        }
    }

    #[test]
    fn extensions() {
        assert_eq!(split_extension("a.tar.gz", false), ("a", ".tar.gz"));
        assert_eq!(split_extension("a.b.txt", false), ("a.b", ".txt"));
        assert_eq!(split_extension(".bashrc", false), (".bashrc", ""));
        assert_eq!(split_extension("v1.2", true), ("v1.2", ""));
        assert_eq!(split_extension(".tar.gz", false), (".tar", ".gz"));
    }

    #[test]
    fn replacing_leaves_the_extension_alone() {
        let plans = plan(&["IMG_1.jpg", "jpg.jpg"], &replace("img_", "$1 "), &[]);
        assert_eq!(new_names(&plans), ["$1 1.jpg", "jpg.jpg"]);
        let plans = plan(&["jpg.jpg"], &replace("jpg", "x"), &[]);
        assert_eq!(new_names(&plans), ["x.jpg"]);
    }

    #[test]
    fn regular_expressions() {
        let mut rule = RenameRule::Replace {
            find: r"(\w+)-(\w+)".into(),
            with: "$2-$1".into(),
            match_case: true,
            regex: true,
        };
        assert_eq!(new_names(&plan(&["a-b.txt"], &rule, &[])), ["b-a.txt"]);
        if let RenameRule::Replace { find, .. } = &mut rule {
            *find = "(".into();
        }
        assert!(plan_names(&items(&["a"]), &rule, &HashMap::new()).is_err());
    }

    #[test]
    fn templates() {
        let plans = plan(&["a{n}.txt", "b.txt"], &template("{name} {n} {x}"), &[]);
        assert_eq!(new_names(&plans), ["a{n} 09 {x}.txt", "b 10 {x}.txt"]);
    }

    #[test]
    fn suggested_names_count_up() {
        let names = |names: &[Option<&str>]| RenameRule::Names {
            names: names.iter().map(|n| n.map(str::to_string)).collect(),
            separator: '-',
        };
        let rule = names(&[Some("cat"), Some("cat"), None, Some("1")]);
        let plans = plan(&["1.jpg", "2.jpg", "3.jpg", "4.jpg"], &rule, &["cat.jpg"]);
        assert_eq!(
            new_names(&plans),
            ["cat-2.jpg", "cat-3.jpg", "3.jpg", "1.jpg"]
        );
        assert!(plans.iter().all(|p| p.problem.is_none()));
    }

    #[test]
    fn problems() {
        let problems = |names: &[&str], rule: &RenameRule, others: &[&str]| -> Vec<_> {
            let plans = plan(names, rule, others);
            plans.into_iter().map(|p| p.problem).collect()
        };
        let (twice, taken) = (Some(NameProblem::Twice), Some(NameProblem::Taken));
        assert_eq!(problems(&["a1", "b1"], &template("x"), &[]), [twice, twice]);
        assert_eq!(problems(&["a"], &replace("a", "b"), &["b"]), [taken]);
        assert_eq!(
            problems(&["a"], &replace("a", ""), &[]),
            [Some(NameProblem::Empty)]
        );
        assert_eq!(
            problems(&["a"], &template("x/y"), &[]),
            [Some(NameProblem::Invalid)]
        );
        // Becomes free, because the file that has it is renamed too.
        assert_eq!(problems(&["9", "10"], &template("{n}"), &[])[1], None);
    }
}
