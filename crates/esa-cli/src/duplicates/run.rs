//! # Run
//!
//! The files of a duplicates run asked a second time, about the pieces the first pass found.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use esa_core::duplicates::{Group, Occurrence, Piece, Settings, Source, differences};
use esa_core::report::duplicates::Described;

use super::sources::{ComparedFile, Sources};
use crate::Failure;

/// The files of a run, to be asked again about the pieces the first pass found.
pub(super) struct Run {
    /// The files that were compared, by the name the report gives them.
    pub(super) files: BTreeMap<String, ComparedFile>,
    pub(super) settings: Settings,
    pub(super) sources: Sources,
}

/// What reads something from the pieces of a file that span the given offsets:
/// `Source::patterns` or `Source::names`.
type ReadPieces<T> = fn(&Source, &[Range<usize>]) -> Vec<Piece<T>>;

impl Run {
    /// What `read` finds for each of `wanted`, in their order: `None` for a piece that is no
    /// longer in its file.
    ///
    /// tradeoff: a file is parsed a second time when pieces of it are asked for, so that the
    /// first pass keeps one fingerprint for each piece of every file and not its tree.
    pub(super) fn read<T: Clone>(
        &mut self,
        wanted: &[Occurrence],
        read: ReadPieces<T>,
    ) -> Result<Vec<Option<T>>, Failure> {
        let mut spans: BTreeMap<&str, Vec<Range<usize>>> = BTreeMap::new();
        for copy in wanted {
            spans.entry(&copy.file).or_default().push(copy.span.clone());
        }
        let mut found: HashMap<(&str, usize, usize), T> = HashMap::new();
        for (name, spans) in &spans {
            let Some(file) = self.files.get(*name) else {
                continue;
            };
            let source = self.sources.of(name, file, &self.settings)?;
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

    /// Each group with what its copies disagree on.
    pub(super) fn describe(&mut self, shown: Vec<Group>) -> Result<Vec<Described>, Failure> {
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
