use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::key_items::{self, GLOB, Item, Kind, OWN, SEPARATOR};

const MAIN: &str = "main";
const GROUPS: &str = "GROUPS";
const GROUP_START: &str = "    Group {";
const NAME_FIELD: &str = "name: ";
const OUTER: [&str; 3] = ["super", "crate", OWN];
const REEXPORTS: usize = 4;
const SHARED: [&str; 31] = [
    "join",
    "party",
    "scenario",
    "pair",
    "window",
    "waits",
    "clock",
    "tape",
    "tape_key",
    "key_items",
    "key_reach",
    "prune",
    "raw",
    "runner",
    "schedule",
    "stepping",
    "normalize",
    "block_changes",
    "entity_moves",
    "light_updates",
    "command_order",
    "console",
    "saved",
    "regions",
    "entity_files",
    "players",
    "world",
    "returning",
    "services",
    "login",
    "intention",
];

struct Module {
    shared: bool,
    folder: PathBuf,
    items: Vec<Item>,
    imports: BTreeMap<String, (String, Option<String>)>,
    globs: Vec<String>,
    bindings: BTreeMap<String, String>,
}

pub struct Sources {
    modules: BTreeMap<String, Module>,
    blocks: BTreeMap<String, String>,
    named: BTreeMap<String, BTreeMap<String, Vec<(String, usize)>>>,
    ambient: BTreeMap<String, Vec<usize>>,
}

#[derive(Default)]
pub struct Reached {
    pub block: String,
    pub items: Vec<(String, String)>,
    pub shared: Vec<String>,
    pub bindings: BTreeSet<String>,
    pub files: BTreeSet<PathBuf>,
}

impl Reached {
    pub fn names(&self, literal: &str) -> bool {
        self.items
            .iter()
            .map(|(_, text)| text)
            .chain(&self.shared)
            .chain([&self.block])
            .any(|text| text.contains(literal))
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("{} can't be read: {error}", path.display()))
}

fn inner<'a, 'b>(path: &'b [&'a str]) -> &'b [&'a str] {
    let outer = path
        .iter()
        .take_while(|segment| OUTER.contains(segment))
        .count();
    &path[outer..]
}

fn module(shared: bool, file: &Path, known: &BTreeSet<String>) -> Module {
    let items = key_items::items(&read(file));
    let mut module = Module {
        shared,
        folder: file
            .parent()
            .expect("a source file sits in a folder")
            .to_owned(),
        items: Vec::new(),
        imports: BTreeMap::new(),
        globs: Vec::new(),
        bindings: BTreeMap::new(),
    };
    for import in items
        .iter()
        .filter_map(|item| {
            if let Kind::Use(imports) = &item.kind {
                Some(imports)
            } else {
                None
            }
        })
        .flatten()
    {
        let whole = import.path.join(SEPARATOR);
        let segments: Vec<&str> = import.path.iter().map(String::as_str).collect();
        let mut path = inner(&segments);
        if import.path.last().is_some_and(|last| last == OWN) {
            path = &path[..path.len().saturating_sub(1)];
        }
        let Some(last) = path.last() else {
            continue;
        };
        let (from, name) = if known.contains(path[0]) {
            (path[0], path.get(1).copied())
        } else if path.len() == 1 && segments.len() > 1 {
            (MAIN, Some(path[0]))
        } else {
            (path[0], None)
        };
        if *last == GLOB {
            if known.contains(from) {
                module.globs.push(from.to_owned());
            }
            module.bindings.insert(format!("{GLOB}{whole}"), whole);
            continue;
        }
        let local = import.alias.clone().unwrap_or_else(|| (*last).to_owned());
        if known.contains(from) {
            module
                .imports
                .insert(local.clone(), (from.to_owned(), name.map(str::to_owned)));
        }
        module.bindings.insert(local, whole);
    }
    module.items = items;
    module
}

impl Sources {
    pub fn read(harness: &Path) -> Sources {
        let main = harness.join(format!("{MAIN}.rs"));
        let files: BTreeMap<String, PathBuf> = key_items::items(&read(&main))
            .into_iter()
            .filter_map(|item| {
                let Kind::Module(path) = item.kind else {
                    return None;
                };
                let name = item.names.into_iter().next()?;
                let file = harness.join(path.unwrap_or_else(|| format!("{name}.rs")));
                file.is_file().then_some((name, file))
            })
            .chain([(MAIN.to_owned(), main)])
            .collect();
        let known: BTreeSet<String> = files.keys().cloned().collect();
        let modules = files
            .iter()
            .map(|(name, file)| {
                (
                    name.clone(),
                    module(SHARED.contains(&name.as_str()), file, &known),
                )
            })
            .collect();
        let mut sources = Sources {
            modules,
            blocks: BTreeMap::new(),
            named: BTreeMap::new(),
            ambient: BTreeMap::new(),
        };
        sources.index();
        sources.cut_blocks();
        sources
    }

    fn index(&mut self) {
        let plain = |item: &Item| matches!(item.kind, Kind::Plain);
        for (name, module) in &self.modules {
            for (at, item) in module
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| plain(item))
            {
                if name == MAIN && item.names.iter().any(|name| name == GROUPS) {
                    continue;
                }
                for declared in &item.names {
                    self.named
                        .entry(name.clone())
                        .or_default()
                        .entry(declared.clone())
                        .or_default()
                        .push((name.clone(), at));
                }
                if item.names.is_empty() {
                    self.ambient.entry(name.clone()).or_default().push(at);
                }
            }
        }
        let mut implemented: Vec<(String, String, String, usize)> = Vec::new();
        let mut unowned: Vec<(String, usize)> = Vec::new();
        for (name, module) in &self.modules {
            for (at, item) in module
                .items
                .iter()
                .enumerate()
                .filter(|(_, item)| matches!(item.kind, Kind::Implementation))
            {
                let before = implemented.len();
                for path in &item.names {
                    let segments: Vec<&str> = path.split(SEPARATOR).collect();
                    for (from, target) in self.targets(name, &segments) {
                        if self
                            .named
                            .get(from)
                            .is_some_and(|names| names.contains_key(target))
                        {
                            implemented.push((
                                from.to_owned(),
                                target.to_owned(),
                                name.clone(),
                                at,
                            ));
                        }
                    }
                }
                if implemented.len() == before {
                    unowned.push((name.clone(), at));
                }
            }
        }
        for (name, at) in unowned {
            self.ambient.entry(name).or_default().push(at);
        }
        for (from, target, name, at) in implemented {
            self.named
                .entry(from)
                .or_default()
                .entry(target)
                .or_default()
                .push((name, at));
        }
    }

    fn cut_blocks(&mut self) {
        let groups = self.modules[MAIN]
            .items
            .iter()
            .find(|item| item.names.iter().any(|name| name == GROUPS))
            .expect("main.rs declares GROUPS");
        for block in groups.text.split(GROUP_START).skip(1) {
            if let Some(name) = self.block_name(block) {
                self.blocks.entry(name).or_insert_with(|| block.to_owned());
            }
        }
    }

    fn block_name(&self, block: &str) -> Option<String> {
        let field = block
            .lines()
            .find_map(|line| line.trim().strip_prefix(NAME_FIELD))?
            .trim_end_matches(',');
        if let Some(literal) = field.strip_prefix('"') {
            return Some(literal.trim_end_matches('"').to_owned());
        }
        let (module, constant) = field.split_once(SEPARATOR)?;
        let (module, at) = self.named.get(module)?.get(constant)?.first()?;
        key_items::first_literal(&self.modules[module].items[*at].text).map(str::to_owned)
    }

    pub fn groups(&self) -> impl Iterator<Item = &str> {
        self.blocks.keys().map(String::as_str)
    }

    fn targets<'a>(&'a self, current: &'a str, whole: &[&'a str]) -> Vec<(&'a str, &'a str)> {
        let path = inner(whole);
        let Some(first) = path.first().copied() else {
            return Vec::new();
        };
        let module = &self.modules[current];
        let mut found = vec![(current, first)];
        if path.len() < whole.len() {
            found.push((MAIN, first));
        }
        match module.imports.get(first) {
            Some((from, Some(name))) => found.push((from.as_str(), name.as_str())),
            Some((from, None)) => found.extend(path.get(1).map(|next| (from.as_str(), *next))),
            None => {}
        }
        if let (Some((from, _)), Some(next)) = (self.modules.get_key_value(first), path.get(1)) {
            found.push((from.as_str(), *next));
        }
        found.extend(module.globs.iter().map(|from| (from.as_str(), first)));
        found
            .into_iter()
            .map(|target| self.exported(target))
            .collect()
    }

    fn exported<'a>(&'a self, mut target: (&'a str, &'a str)) -> (&'a str, &'a str) {
        for _ in 0..REEXPORTS {
            if self
                .named
                .get(target.0)
                .is_some_and(|names| names.contains_key(target.1))
            {
                break;
            }
            match self
                .modules
                .get(target.0)
                .and_then(|module| module.imports.get(target.1))
            {
                Some((from, Some(name))) => target = (from.as_str(), name.as_str()),
                _ => break,
            }
        }
        target
    }

    pub fn reach(&self, group: &str, roots: &[&str]) -> Reached {
        let block = self
            .blocks
            .get(group)
            .unwrap_or_else(|| panic!("main.rs has a block for group {group}"));
        let mut reached = Reached {
            block: block.clone(),
            ..Reached::default()
        };
        let mut seen: BTreeSet<(&str, usize)> = BTreeSet::new();
        let mut entered: BTreeSet<&str> = BTreeSet::new();
        let mut pending: Vec<(&str, usize)> = Vec::new();
        let mut texts: Vec<(&str, &str)> = roots
            .iter()
            .map(|root| (MAIN, *root))
            .chain([(MAIN, block.as_str())])
            .collect();
        loop {
            while let Some((current, text)) = texts.pop() {
                let module = &self.modules[current];
                reached.files.extend(
                    key_items::included(text)
                        .into_iter()
                        .map(|name| module.folder.join(name)),
                );
                reached.bindings.extend(
                    module
                        .bindings
                        .iter()
                        .filter(|(local, _)| local.starts_with(GLOB))
                        .map(|(local, _)| format!("{current} {local}")),
                );
                for path in key_items::paths(text) {
                    if let Some(whole) = inner(&path)
                        .first()
                        .and_then(|first| module.bindings.get(*first))
                    {
                        reached
                            .bindings
                            .insert(format!("{current} {} {whole}", inner(&path)[0]));
                    }
                    for (from, name) in self.targets(current, &path) {
                        for (owner, at) in self
                            .named
                            .get(from)
                            .and_then(|names| names.get(name))
                            .into_iter()
                            .flatten()
                        {
                            if seen.insert((owner.as_str(), *at)) {
                                pending.push((owner.as_str(), *at));
                            }
                        }
                    }
                }
            }
            let Some((owner, at)) = pending.pop() else {
                break;
            };
            let module = &self.modules[owner];
            let text = module.items[at].text.as_str();
            if module.shared {
                reached.shared.push(text.to_owned());
                continue;
            }
            if entered.insert(owner) {
                for ambient in self.ambient.get(owner).into_iter().flatten() {
                    if seen.insert((owner, *ambient)) {
                        pending.push((owner, *ambient));
                    }
                }
            }
            texts.push((owner, text));
        }
        reached.items = seen
            .into_iter()
            .filter(|(owner, _)| !self.modules[*owner].shared)
            .map(|(owner, at)| (owner.to_owned(), self.modules[owner].items[at].text.clone()))
            .collect();
        reached.shared.sort();
        reached
    }
}
