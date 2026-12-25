//! # Compare
//!
//! A whole comparison: the pieces of every file of a run in, the groups to show out, each with
//! what its copies disagree on. The files are read a second time, for the pieces the first pass
//! found, through a function the host gives, so the command line reads them from disk and a
//! module from the request it was sent.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use esa_grammars::Grammar;

use super::groups::{FileFragments, Group, Occurrence, groups};
use super::names::{Piece, Source, differences};
use super::{Settings, Shape};
use crate::analyze::{AnalysisError, SourceFile};

/// A group with what its copies disagree on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    pub group: Group,
    /// For each name that is not the same in every copy, what each copy calls it
    /// (`differences`). Empty when the copies are the same text.
    pub differences: Vec<Vec<String>>,
}

/// What a comparison found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The groups to show, the one that repeats the most code first.
    pub shown: Vec<Described>,
    /// How many groups there are, shown or not.
    pub groups: usize,
}

/// Why a comparison ended without a result.
#[derive(Debug)]
pub enum CompareError<E> {
    /// The host could not give the text of a file.
    Read(E),
    /// A file could not be parsed.
    Analysis { file: String, error: AnalysisError },
}

/// How much text the parsed files that are kept may hold together, in bytes.
///
/// tradeoff: a parsed file takes many times the memory of its text, so the files kept are
/// bounded by their text, and a run over more text than this parses some files again.
const KEPT_TEXT: usize = 4 * 1024 * 1024;

/// A parsed file that is kept, with its name in the report and the bytes of its text.
struct Kept {
    name: String,
    text: usize,
    source: Source,
}

/// What reads something from the pieces of a file that span the given offsets:
/// `Source::patterns` or `Source::names`.
type ReadPieces<T> = fn(&Source, &[Range<usize>]) -> Vec<Piece<T>>;

/// The files of a run, to be asked again about the pieces the first pass found.
struct Asked<'run, R> {
    /// What parses each file that was compared, by the name the report gives it.
    grammars: HashMap<&'run str, Grammar>,
    settings: Settings,
    /// Gives the text of a file by that name.
    text_of: R,
    /// The parsed files that are kept between the rounds, the one used last at the end.
    kept: Vec<Kept>,
}

impl<'text, E, R> Asked<'_, R>
where
    R: FnMut(&str) -> Result<Cow<'text, str>, E>,
{
    /// The parsed file of this name, read now when it is not kept.
    ///
    /// decision: the file that was used longest ago is let go first. The last rounds of a run
    /// ask again and again about the few files that hold copies inside copies.
    /// invariant: the file asked for is kept, whatever its size, so the answer can borrow it.
    fn source(&mut self, name: &str, grammar: Grammar) -> Result<&Source, CompareError<E>> {
        let kept = match self.kept.iter().position(|kept| kept.name == name) {
            Some(place) => self.kept.remove(place),
            None => {
                let text = (self.text_of)(name).map_err(CompareError::Read)?;
                let file = SourceFile { name, text: &text };
                let source = Source::read(file, grammar, &self.settings).map_err(|error| {
                    CompareError::Analysis {
                        file: name.to_owned(),
                        error,
                    }
                })?;
                Kept {
                    name: name.to_owned(),
                    text: text.len(),
                    source,
                }
            }
        };
        let mut held: usize = self.kept.iter().map(|kept| kept.text).sum();
        while held + kept.text > KEPT_TEXT && !self.kept.is_empty() {
            held -= self.kept.remove(0).text;
        }
        self.kept.push(kept);
        Ok(&self.kept[self.kept.len() - 1].source)
    }

    /// What `read` finds for each of `wanted`, in their order: `None` for a piece that is no
    /// longer in its file.
    ///
    /// tradeoff: a file is parsed a second time when pieces of it are asked for, so that the
    /// first pass keeps one fingerprint for each piece of every file and not its tree.
    fn read<T: Clone>(
        &mut self,
        wanted: &[Occurrence],
        read: ReadPieces<T>,
    ) -> Result<Vec<Option<T>>, CompareError<E>> {
        let mut spans: BTreeMap<&str, Vec<Range<usize>>> = BTreeMap::new();
        for copy in wanted {
            spans.entry(&copy.file).or_default().push(copy.span.clone());
        }
        let mut found: HashMap<(&str, usize, usize), T> = HashMap::new();
        for (name, spans) in &spans {
            let Some(grammar) = self.grammars.get(*name).copied() else {
                continue;
            };
            let source = self.source(name, grammar)?;
            for piece in read(source, spans) {
                found.insert((name, piece.span.start, piece.span.end), piece.value);
            }
        }
        Ok(wanted
            .iter()
            .map(|copy| {
                found
                    .get(&(copy.file.as_str(), copy.span.start, copy.span.end))
                    .cloned()
            })
            .collect())
    }

    fn patterns(&mut self, wanted: &[Occurrence]) -> Result<Vec<Option<Shape>>, CompareError<E>> {
        self.read(wanted, Source::patterns)
    }

    /// Each group with what its copies disagree on.
    fn describe(&mut self, shown: Vec<Group>) -> Result<Vec<Described>, CompareError<E>> {
        let copies: Vec<Occurrence> = shown
            .iter()
            .flat_map(|group| group.copies.iter().cloned())
            .collect();
        let mut names = self.read(&copies, Source::names)?.into_iter();
        Ok(shown
            .into_iter()
            .map(|group| {
                let lists: Vec<Vec<String>> =
                    names.by_ref().take(group.copies.len()).flatten().collect();
                Described {
                    differences: differences(&lists),
                    group,
                }
            })
            .collect())
    }
}

/// Compare the files of a run: `files` holds the pieces of each (`fragments`), `text_of` gives
/// the text of a file by the name it has there, and `shown` says how many of the groups found
/// are described.
///
/// invariant: `text_of` is asked only about the files of `files`, and only about those that
/// hold a piece another file, or the same, could be a copy of.
/// invariant: only the groups shown are described, since reading the names of a group costs a
/// parse of each of its files.
pub fn compare<'text, E>(
    files: &[FileFragments],
    settings: &Settings,
    shown: impl FnOnce(usize) -> usize,
    text_of: impl FnMut(&str) -> Result<Cow<'text, str>, E>,
) -> Result<Found, CompareError<E>> {
    let mut asked = Asked {
        grammars: files
            .iter()
            .map(|file| (file.file.as_str(), file.grammar))
            .collect(),
        settings: *settings,
        text_of,
        kept: Vec::new(),
    };
    let all = groups(files, settings, |wanted| asked.patterns(wanted))?;
    let found = all.len();
    let shown: Vec<Group> = all.into_iter().take(shown(found)).collect();
    Ok(Found {
        shown: asked.describe(shown)?,
        groups: found,
    })
}
