//! The fast path: the full build run incrementally.
//!
//! The steps are the full path's (`slideglance_doc::build`): every module transformed by
//! `slideglance-author`, the entry evaluated by `slideglance-script`, the parts built by
//! `slideglance-registry` and laid out by `slideglance-doc`. What is kept between builds is
//! what those steps would compute again from the same input:
//!
//! - each module's transformed code, keyed by its path and the SHA-256 of its source, so only
//!   a changed module is transformed again;
//! - the evaluated tree and the build made from it, so a change that evaluates to the same
//!   tree (a comment, formatting) and touches no other file builds nothing. The registry and
//!   the layout also read the files that are not modules (pictures, fonts, preserved parts),
//!   so a change to one of those always builds.
//!
//! Evaluation always runs on the whole deck. The differential test holds this path equal to
//! the full one on every edit.
//!
//! Bound: one transformed module per module source of the deck; entries of sources that left
//! the deck are released on the next build.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use sha2::{Digest, Sha256};
use slideglance_author::AuthorError;
use slideglance_doc::{Built, DocError, Files, LayoutFailure};
use slideglance_font::AppFonts;
use slideglance_registry::{Finding, Node, Registry};

/// Whether a path is a source the deck's modules are made from: the rule of
/// `slideglance_doc::evaluate`.
fn is_module(path: &str) -> bool {
    [".tsx", ".ts", ".jsx", ".js"]
        .iter()
        .any(|ext| path.ends_with(ext))
        && !path.ends_with(".d.ts")
}

/// The files changed since the last build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Changed {
    /// Every file: nothing built before is known to still hold.
    All,
    /// These files, by deck path.
    Files(BTreeSet<String>),
}

/// The work the builds have done, counted per step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// Modules transformed.
    pub transforms: u64,
    /// Decks evaluated.
    pub evaluations: u64,
    /// Parts built from an evaluated tree and laid out.
    pub builds: u64,
}

/// What the fast path keeps between builds.
#[derive(Default)]
pub struct Pipeline {
    /// Each module's source hash and transformed code, by path.
    transformed: BTreeMap<String, ([u8; 32], String)>,
    /// The tree the last build evaluated, and what it built.
    last: Option<(Node, Result<Built, Failure>)>,
    work: Work,
}

impl Pipeline {
    /// Builds `files` as `slideglance_doc::build` does, reusing what the last build computed
    /// from the same input. `changed` names the files changed since the last build.
    pub fn build(
        &mut self,
        files: &Files,
        entry: &str,
        fonts: Option<&Arc<AppFonts>>,
        changed: &Changed,
    ) -> Result<Built, DocError> {
        let modules = self.transform(files);
        let others_changed = match changed {
            Changed::All => true,
            Changed::Files(paths) => paths.iter().any(|p| !is_module(p)),
        };
        if others_changed {
            self.last = None;
        }
        let modules = modules?;
        self.work.evaluations += 1;
        let tree = slideglance_script::evaluate(modules, entry).map_err(DocError::Script)?;
        if let Some((last, built)) = &self.last
            && *last == tree
        {
            return built.clone().map_err(Failure::into_error);
        }
        self.work.builds += 1;
        let built = match slideglance_registry::build_deck(&Registry::new(), &tree, files) {
            Err(findings) => Err(Failure::Model(findings)),
            Ok(b) => match slideglance_doc::lay_out(b, files, fonts) {
                Ok(built) => Ok(built),
                Err(DocError::Layout(failure)) => Err(Failure::Layout(failure)),
                // `lay_out` fails with its layout's failure only.
                Err(other) => return Err(other),
            },
        };
        let out = built.clone().map_err(Failure::into_error);
        self.last = Some((tree, built));
        out
    }

    /// Every module of `files` transformed, from the cache where its source is unchanged.
    fn transform(&mut self, files: &Files) -> Result<BTreeMap<String, String>, DocError> {
        self.transformed
            .retain(|path, _| files.contains_key(path) && is_module(path));
        let mut modules = BTreeMap::new();
        let mut errors = Vec::new();
        for (path, bytes) in files.iter().filter(|(p, _)| is_module(p)) {
            let Ok(text) = std::str::from_utf8(bytes) else {
                errors.push(AuthorError {
                    file: path.clone(),
                    messages: vec!["the source is not UTF-8".into()],
                });
                continue;
            };
            let hash: [u8; 32] = Sha256::digest(bytes).into();
            if let Some((h, js)) = self.transformed.get(path)
                && *h == hash
            {
                modules.insert(path.clone(), js.clone());
                continue;
            }
            self.work.transforms += 1;
            match slideglance_author::transform(path, text) {
                Ok(js) => {
                    self.transformed.insert(path.clone(), (hash, js.clone()));
                    modules.insert(path.clone(), js);
                }
                Err(e) => errors.push(e),
            }
        }
        if errors.is_empty() {
            Ok(modules)
        } else {
            Err(DocError::Author(errors))
        }
    }

    /// The work done so far.
    pub fn work(&self) -> Work {
        self.work
    }

    /// The transformed modules held.
    pub fn held(&self) -> usize {
        self.transformed.len()
    }
}

/// Why a kept tree did not build: the steps after evaluation fail only these ways.
#[derive(Debug, Clone)]
enum Failure {
    Model(Vec<Finding>),
    Layout(LayoutFailure),
}

impl Failure {
    fn into_error(self) -> DocError {
        match self {
            Failure::Model(findings) => DocError::Model(findings),
            Failure::Layout(failure) => DocError::Layout(failure),
        }
    }
}
