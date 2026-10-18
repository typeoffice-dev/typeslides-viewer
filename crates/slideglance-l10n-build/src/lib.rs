//! The apps' Fluent resources checked and turned into code, with no runtime of their own: a
//! crate that ships screen text keeps it in `strings/<language>/<file>.ftl` and calls
//! [`generate`] from its build script, which writes the key constants (from the `en` files) and
//! a table of every file, embedded with `include_str!`, for `slideglance-l10n` to load.
//!
//! [`check`] is the key check: every supported language has the files `en` has, each with the
//! same messages and attributes and using only the variables `en` uses. [`check_tree`] runs it
//! over every `strings` folder under a workspace, so a crate that forgets to call it is still
//! caught. Both take the languages to require from the caller; [`generate`] requires
//! [`SUPPORTED`], which `slideglance-l10n` re-exports.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{
    CallArguments, Entry, Expression, InlineExpression, Pattern, PatternElement,
};
use fluent_syntax::parser;

/// The languages the apps ship, Korean and English first. Adding one means adding every
/// crate's `strings/<language>/`; the key check then reports each key that language lacks.
pub const SUPPORTED: [&str; 2] = ["ko", "en"];

/// The language whose files declare the keys; every other language matches it.
pub const SOURCE_LANGUAGE: &str = "en";

/// One resource file: `strings/<lang>/<name>`.
#[derive(Clone, Debug)]
pub struct FtlFile {
    /// The language folder it is in.
    pub lang: String,
    /// The file name, `viewer.ftl`.
    pub name: String,
    /// Where it was read from.
    pub path: PathBuf,
    /// What it holds.
    pub text: String,
}

/// What one message or term declares: its attributes and the variables its value and
/// attributes use.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    /// Whether it has a value of its own (an attribute-only message has none).
    pub value: bool,
    /// Its attribute names.
    pub attributes: BTreeSet<String>,
    /// The variables (`$name`) it uses anywhere.
    pub variables: BTreeSet<String>,
}

/// Why resources could not be read or turned into code.
#[derive(Debug)]
pub enum BuildError {
    /// A folder or file did not read.
    Io(PathBuf, io::Error),
    /// The resources break the key check.
    Problems(Vec<Problem>),
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildError::Io(path, e) => write!(f, "{}: {e}", path.display()),
            BuildError::Problems(problems) => {
                for p in problems {
                    writeln!(f, "{p}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for BuildError {}

/// One way resources break the key check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A file does not parse as Fluent.
    Syntax { path: PathBuf, error: String },
    /// A file declares the same id twice.
    Duplicate { path: PathBuf, id: String },
    /// A supported language has no folder, or lacks a file `en` has.
    MissingFile { lang: String, name: String },
    /// A language has a file `en` does not.
    ExtraFile { lang: String, name: String },
    /// A language lacks a message (or attribute: `id.attr`) `en` has.
    Missing {
        lang: String,
        name: String,
        key: String,
    },
    /// A language has a message (or attribute) `en` does not.
    Extra {
        lang: String,
        name: String,
        key: String,
    },
    /// A language uses a variable `en` does not give.
    Variable {
        lang: String,
        name: String,
        key: String,
        variable: String,
    },
    /// Two keys turn into the same constant name.
    Constant {
        name: String,
        keys: (String, String),
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Syntax { path, error } => write!(f, "{}: {error}", path.display()),
            Problem::Duplicate { path, id } => write!(f, "{}: `{id}` twice", path.display()),
            Problem::MissingFile { lang, name } => write!(f, "{lang}/{name}: missing"),
            Problem::ExtraFile { lang, name } => write!(f, "{lang}/{name}: not in en"),
            Problem::Missing { lang, name, key } => write!(f, "{lang}/{name}: `{key}` missing"),
            Problem::Extra { lang, name, key } => write!(f, "{lang}/{name}: `{key}` not in en"),
            Problem::Variable {
                lang,
                name,
                key,
                variable,
            } => {
                write!(
                    f,
                    "{lang}/{name}: `{key}` uses `${variable}`, which en does not give"
                )
            }
            Problem::Constant { name, keys } => {
                write!(
                    f,
                    "`{}` and `{}` both make the constant {name}",
                    keys.0, keys.1
                )
            }
        }
    }
}

/// Every `strings/<lang>/*.ftl` under `strings`, sorted by language and name. A missing
/// `strings` folder holds no files.
///
/// # Errors
///
/// A folder or file that exists and does not read.
pub fn read_strings(strings: &Path) -> Result<Vec<FtlFile>, BuildError> {
    let mut files = Vec::new();
    if !strings.is_dir() {
        return Ok(files);
    }
    for lang in sorted_entries(strings)? {
        if !lang.is_dir() {
            continue;
        }
        let Some(lang_name) = file_name(&lang) else {
            continue;
        };
        for path in sorted_entries(&lang)? {
            if path.extension().is_none_or(|e| e != "ftl") {
                continue;
            }
            let Some(name) = file_name(&path) else {
                continue;
            };
            let text = fs::read_to_string(&path).map_err(|e| BuildError::Io(path.clone(), e))?;
            files.push(FtlFile {
                lang: lang_name.clone(),
                name,
                path,
                text,
            });
        }
    }
    Ok(files)
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>, BuildError> {
    let read = fs::read_dir(dir).map_err(|e| BuildError::Io(dir.to_path_buf(), e))?;
    let mut paths = Vec::new();
    for entry in read {
        paths.push(
            entry
                .map_err(|e| BuildError::Io(dir.to_path_buf(), e))?
                .path(),
        );
    }
    paths.sort();
    Ok(paths)
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name().and_then(|n| n.to_str()).map(str::to_owned)
}

/// What `text` declares, by id (terms keep their leading `-`).
///
/// # Errors
///
/// The parser's errors and any id declared twice, as problems of `path`.
pub fn declared(path: &Path, text: &str) -> Result<BTreeMap<String, Declared>, Vec<Problem>> {
    let resource = match parser::parse(text) {
        Ok(r) => r,
        Err((_, errors)) => {
            return Err(errors
                .into_iter()
                .map(|e| Problem::Syntax {
                    path: path.to_path_buf(),
                    error: format!("{e:?}"),
                })
                .collect());
        }
    };
    let mut out = BTreeMap::new();
    let mut problems = Vec::new();
    for entry in &resource.body {
        let (id, value, attributes) = match entry {
            Entry::Message(m) => (m.id.name.to_string(), m.value.as_ref(), &m.attributes),
            Entry::Term(t) => (format!("-{}", t.id.name), Some(&t.value), &t.attributes),
            _ => continue,
        };
        let mut d = Declared {
            value: value.is_some(),
            ..Declared::default()
        };
        if let Some(v) = value {
            pattern_variables(v, &mut d.variables);
        }
        for a in attributes {
            d.attributes.insert(a.id.name.to_string());
            pattern_variables(&a.value, &mut d.variables);
        }
        if out.insert(id.clone(), d).is_some() {
            problems.push(Problem::Duplicate {
                path: path.to_path_buf(),
                id,
            });
        }
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems)
    }
}

fn pattern_variables(pattern: &Pattern<&str>, out: &mut BTreeSet<String>) {
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            expression_variables(expression, out);
        }
    }
}

fn expression_variables(expression: &Expression<&str>, out: &mut BTreeSet<String>) {
    match expression {
        Expression::Inline(e) => inline_variables(e, out),
        Expression::Select { selector, variants } => {
            inline_variables(selector, out);
            for v in variants {
                pattern_variables(&v.value, out);
            }
        }
    }
}

fn inline_variables(expression: &InlineExpression<&str>, out: &mut BTreeSet<String>) {
    match expression {
        InlineExpression::VariableReference { id } => {
            out.insert(id.name.to_string());
        }
        InlineExpression::FunctionReference { arguments, .. } => {
            arguments_variables(arguments, out);
        }
        InlineExpression::TermReference {
            arguments: Some(arguments),
            ..
        } => {
            arguments_variables(arguments, out);
        }
        InlineExpression::Placeable { expression } => expression_variables(expression, out),
        InlineExpression::StringLiteral { .. }
        | InlineExpression::NumberLiteral { .. }
        | InlineExpression::MessageReference { .. }
        | InlineExpression::TermReference {
            arguments: None, ..
        } => {}
    }
}

fn arguments_variables(arguments: &CallArguments<&str>, out: &mut BTreeSet<String>) {
    for a in &arguments.positional {
        inline_variables(a, out);
    }
    for a in &arguments.named {
        inline_variables(&a.value, out);
    }
}

/// The key check over one crate's files: every language in `supported` has every `en` file
/// with the same keys and attributes and no variable `en` does not use; no file fails to
/// parse or declares an id twice; no language other than the supported ones and `en` is
/// checked for completeness, but each is checked for extra keys.
#[must_use]
pub fn check(files: &[FtlFile], supported: &[&str]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut by_lang: BTreeMap<&str, BTreeMap<&str, BTreeMap<String, Declared>>> = BTreeMap::new();
    for f in files {
        match declared(&f.path, &f.text) {
            Ok(d) => {
                by_lang
                    .entry(f.lang.as_str())
                    .or_default()
                    .insert(f.name.as_str(), d);
            }
            Err(p) => problems.extend(p),
        }
    }
    if !problems.is_empty() {
        return problems;
    }
    let empty = BTreeMap::new();
    let source = by_lang.get(SOURCE_LANGUAGE).unwrap_or(&empty);
    let mut langs: BTreeSet<&str> = supported.iter().copied().collect();
    langs.extend(by_lang.keys().copied());
    langs.remove(SOURCE_LANGUAGE);
    for lang in langs {
        let target = by_lang.get(lang).unwrap_or(&empty);
        let complete = supported.contains(&lang);
        for (name, en) in source {
            let Some(other) = target.get(name) else {
                if complete {
                    problems.push(Problem::MissingFile {
                        lang: lang.into(),
                        name: (*name).into(),
                    });
                }
                continue;
            };
            compare(lang, name, en, other, complete, &mut problems);
        }
        for name in target.keys().filter(|n| !source.contains_key(*n)) {
            problems.push(Problem::ExtraFile {
                lang: lang.into(),
                name: (*name).into(),
            });
        }
    }
    problems
}

fn compare(
    lang: &str,
    name: &str,
    en: &BTreeMap<String, Declared>,
    other: &BTreeMap<String, Declared>,
    complete: bool,
    problems: &mut Vec<Problem>,
) {
    let missing = |key: String| Problem::Missing {
        lang: lang.into(),
        name: name.into(),
        key,
    };
    let extra = |key: String| Problem::Extra {
        lang: lang.into(),
        name: name.into(),
        key,
    };
    for (id, e) in en {
        let Some(o) = other.get(id) else {
            if complete {
                problems.push(missing(id.clone()));
            }
            continue;
        };
        if complete && e.value && !o.value {
            problems.push(missing(id.clone()));
        }
        if o.value && !e.value {
            problems.push(extra(id.clone()));
        }
        if complete {
            for a in e.attributes.difference(&o.attributes) {
                problems.push(missing(format!("{id}.{a}")));
            }
        }
        for a in o.attributes.difference(&e.attributes) {
            problems.push(extra(format!("{id}.{a}")));
        }
        for v in o.variables.difference(&e.variables) {
            problems.push(Problem::Variable {
                lang: lang.into(),
                name: name.into(),
                key: id.clone(),
                variable: v.clone(),
            });
        }
    }
    for id in other.keys().filter(|id| !en.contains_key(*id)) {
        problems.push(extra(id.clone()));
    }
}

/// [`check`] over every `strings` folder under `root`, skipping `target` and hidden folders.
///
/// # Errors
///
/// A folder or file that exists and does not read.
pub fn check_tree(root: &Path, supported: &[&str]) -> Result<Vec<Problem>, BuildError> {
    let mut problems = Vec::new();
    for strings in strings_folders(root)? {
        problems.extend(check(&read_strings(&strings)?, supported));
    }
    Ok(problems)
}

/// Every folder named `strings` under `root`, skipping `target` and hidden folders, sorted.
///
/// # Errors
///
/// A folder that exists and does not read.
pub fn strings_folders(root: &Path) -> Result<Vec<PathBuf>, BuildError> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for path in sorted_entries(&dir)? {
            if !path.is_dir() {
                continue;
            }
            let name = file_name(&path).unwrap_or_default();
            if name == "target" || name.starts_with('.') {
                continue;
            }
            if name == "strings" {
                out.push(path);
            } else {
                stack.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The constant a key turns into: `viewer-exit` → `VIEWER_EXIT`, attribute `tooltip` of it →
/// `VIEWER_EXIT__TOOLTIP`.
#[must_use]
pub fn constant_name(id: &str, attribute: Option<&str>) -> String {
    let upper = |s: &str| s.replace('-', "_").to_ascii_uppercase();
    match attribute {
        Some(a) => format!("{}__{}", upper(id), upper(a)),
        None => upper(id),
    }
}

/// The code for one crate's `strings` folder: `RESOURCES`, every file embedded, and `keys`,
/// one constant for each `en` message with a value and each attribute. The consumer includes
/// it as `mod l10n { include!(concat!(env!("OUT_DIR"), "/l10n.rs")); }`.
///
/// # Errors
///
/// A file that does not read, any [`check`] problem, or two keys making one constant.
pub fn generate_code(
    crate_name: &str,
    strings: &Path,
    supported: &[&str],
) -> Result<String, BuildError> {
    let files = read_strings(strings)?;
    let mut problems = check(&files, supported);
    if !problems.is_empty() {
        return Err(BuildError::Problems(problems));
    }
    let mut constants: BTreeMap<String, (String, Option<String>)> = BTreeMap::new();
    for f in files.iter().filter(|f| f.lang == SOURCE_LANGUAGE) {
        let declared = declared(&f.path, &f.text).map_err(BuildError::Problems)?;
        for (id, d) in declared.iter().filter(|(id, _)| !id.starts_with('-')) {
            let mut keys = Vec::new();
            if d.value {
                keys.push(None);
            }
            keys.extend(d.attributes.iter().map(|a| Some(a.clone())));
            for attr in keys {
                let name = constant_name(id, attr.as_deref());
                let key = (id.clone(), attr);
                if let Some(prev) = constants.insert(name.clone(), key.clone()) {
                    let show = |k: &(String, Option<String>)| match &k.1 {
                        Some(a) => format!("{}.{a}", k.0),
                        None => k.0.clone(),
                    };
                    problems.push(Problem::Constant {
                        name,
                        keys: (show(&prev), show(&key)),
                    });
                }
            }
        }
    }
    if !problems.is_empty() {
        return Err(BuildError::Problems(problems));
    }
    let mut out = String::new();
    out.push_str("// Generated by slideglance-l10n-build from the crate's strings folder.\n");
    out.push_str("use slideglance_l10n::{ResourceFile, Resources};\n\n");
    out.push_str("/// Every resource file this crate ships, embedded.\n");
    out.push_str(&format!(
        "pub static RESOURCES: Resources = Resources::new({crate_name:?}, &[\n"
    ));
    for f in &files {
        let path = f
            .path
            .canonicalize()
            .map_err(|e| BuildError::Io(f.path.clone(), e))?;
        out.push_str(&format!(
            "    ResourceFile::new({:?}, {:?}, include_str!({:?})),\n",
            f.lang, f.name, path
        ));
    }
    out.push_str("]);\n\n");
    out.push_str(
        "/// One constant for each message and attribute the crate's `en` files declare.\n",
    );
    out.push_str("#[allow(dead_code)]\npub mod keys {\n    use slideglance_l10n::Key;\n\n");
    for (name, (id, attr)) in &constants {
        match attr {
            Some(a) => out.push_str(&format!(
                "    pub const {name}: Key = Key::attribute({id:?}, {a:?});\n"
            )),
            None => out.push_str(&format!(
                "    pub const {name}: Key = Key::message({id:?});\n"
            )),
        }
    }
    out.push_str("}\n");
    Ok(out)
}

/// The build-script step: requires [`SUPPORTED`] and writes [`generate_code`] for `<manifest dir>/strings` to
/// `$OUT_DIR/l10n.rs` and asks cargo to run again when a file changes.
///
/// # Errors
///
/// What [`generate_code`] refuses, a missing build-script variable, or the file not written.
pub fn generate() -> Result<(), BuildError> {
    let var = |name: &str| {
        std::env::var_os(name).map(PathBuf::from).ok_or_else(|| {
            BuildError::Io(
                PathBuf::from(name),
                io::Error::from(io::ErrorKind::NotFound),
            )
        })
    };
    let manifest = var("CARGO_MANIFEST_DIR")?;
    let out_dir = var("OUT_DIR")?;
    let crate_name = std::env::var("CARGO_PKG_NAME").unwrap_or_default();
    let strings = manifest.join("strings");
    println!("cargo:rerun-if-changed={}", strings.display());
    for f in read_strings(&strings)? {
        println!("cargo:rerun-if-changed={}", f.path.display());
    }
    let code = generate_code(&crate_name, &strings, &SUPPORTED)?;
    let out = out_dir.join("l10n.rs");
    fs::write(&out, code).map_err(|e| BuildError::Io(out, e))
}
