//! # Runs
//!
//! The runs of statements that occur in several places: `b; c; d` in the middle of one function
//! and at the end of another, where neither function nor any one statement is a copy.
//!
//! The statements of all lists of a run are laid out as one text, each statement a symbol that
//! stands for its outline. A run that repeats is a stretch of that text that occurs more than
//! once, and the stretches that cannot be made longer at their end without losing a place are
//! read from the text's suffixes in their sorted order: neighbours there start alike.
//!
//! decision: the suffixes are sorted, and no window of statements is hashed. Every window of
//! every list is the square of a list's length, and a bound on the window would report a long
//! run as many short ones that overlap.

use std::collections::HashMap;
use std::ops::Range;

use super::Settings;
use super::fragments::{Fragment, SHORTEST_RUN};
use super::groups::{FileFragments, Group, Occurrence};
use super::periods::Places;
use super::shape::Shape;

/// One statement in the text of all lists, or the end of a list.
#[derive(Clone, Copy)]
struct Statement<'run> {
    /// The file the statement is in, by its place among the files.
    file: usize,
    /// The statement, or `None` where a list ends.
    piece: Option<&'run Fragment>,
}

/// The statements of all lists of a run as one text.
///
/// invariant: two statements have the same symbol exactly when they have the same outline in
/// the same language. Each list ends with a symbol no other place has, so no stretch that
/// repeats goes from one list into the next.
struct Text<'run> {
    symbols: Vec<usize>,
    statements: Vec<Statement<'run>>,
    /// The tokens of all statements before each place, and at the end those of all.
    tokens_before: Vec<usize>,
}

impl<'run> Text<'run> {
    fn of(files: &'run [FileFragments]) -> Self {
        let mut known: HashMap<(&str, Shape), usize> = HashMap::new();
        let mut text = Self {
            symbols: Vec::new(),
            statements: Vec::new(),
            tokens_before: vec![0],
        };
        for (file, compared) in files.iter().enumerate() {
            let language = compared.grammar.language_id();
            for list in &compared.fragments.lists {
                for piece in list {
                    let next = known.len();
                    let symbol = *known.entry((language, piece.outline)).or_insert(next);
                    // Even numbers are outlines, and odd ones the ends of lists.
                    let statement = Statement {
                        file,
                        piece: Some(piece),
                    };
                    text.push(symbol * 2, statement);
                }
                text.push(text.symbols.len() * 2 + 1, Statement { file, piece: None });
            }
        }
        text
    }

    fn push(&mut self, symbol: usize, statement: Statement<'run>) {
        let before = self.tokens_before[self.symbols.len()];
        self.tokens_before
            .push(before + statement.piece.map_or(0, |piece| piece.tokens));
        self.symbols.push(symbol);
        self.statements.push(statement);
    }

    fn tokens(&self, places: Range<usize>) -> usize {
        self.tokens_before[places.end] - self.tokens_before[places.start]
    }

    /// The run of statements at some places, as a copy of a group.
    fn occurrence(&self, files: &[FileFragments], places: Range<usize>) -> Option<Occurrence> {
        let first = self.statements[places.start];
        let last = self.statements[places.end - 1];
        let (first_piece, last_piece) = (first.piece?, last.piece?);
        Some(Occurrence {
            file: files[first.file].file.clone(),
            lines: (first_piece.lines.0, last_piece.lines.1),
            span: first_piece.span.start..last_piece.span.end,
        })
    }
}

/// The places of a text in the order of what starts there: the suffix array.
///
/// decision: sorted by doubling, each round ordering the places by twice as many symbols as
/// the one before. Comparing two suffixes symbol by symbol is as long as what they share, and
/// a generated table of a thousand like statements shares nearly all of itself.
fn sorted_places(symbols: &[usize]) -> Vec<usize> {
    let count = symbols.len();
    let mut places: Vec<usize> = (0..count).collect();
    let mut rank: Vec<usize> = symbols.to_vec();
    let mut width = 1;
    loop {
        let key = |place: usize| {
            (
                rank[place],
                rank.get(place + width).map_or(0, |rank| rank + 1),
            )
        };
        places.sort_unstable_by_key(|place| key(*place));
        let next = ranks(&places, key);
        // Every list ends with its own symbol, so no two suffixes are the same.
        let all_differ = places.last().is_none_or(|last| next[*last] == count - 1);
        rank = next;
        if all_differ {
            return places;
        }
        width *= 2;
    }
}

/// The rank of each place, given the places in the order of their keys: places with the same
/// key have the same rank, and the ranks count up from 0 without a gap.
fn ranks<K: PartialEq>(places: &[usize], key: impl Fn(usize) -> K) -> Vec<usize> {
    let mut rank = vec![0; places.len()];
    for pair in places.windows(2) {
        rank[pair[1]] = rank[pair[0]] + usize::from(key(pair[0]) != key(pair[1]));
    }
    rank
}

/// How many symbols each place in the sorted order shares with the one before it, from its
/// start. The first shares none.
fn shared_with_previous(symbols: &[usize], places: &[usize]) -> Vec<usize> {
    let mut order = vec![0; places.len()];
    for (at, place) in places.iter().enumerate() {
        order[*place] = at;
    }
    let mut shared = vec![0; places.len()];
    let mut length = 0_usize;
    for (place, at) in order.iter().copied().enumerate() {
        if at == 0 {
            length = 0;
            continue;
        }
        let before = places[at - 1];
        while symbols.get(place + length) == symbols.get(before + length)
            && place + length < symbols.len()
        {
            length += 1;
        }
        shared[at] = length;
        // The next place shares at most one symbol less with its neighbour.
        length = length.saturating_sub(1);
    }
    shared
}

/// A stretch that occurs at several places: the places `sorted[among]` all start with the same
/// `length` symbols, and no place outside them does.
pub(super) struct Repeat {
    pub(super) length: usize,
    pub(super) among: Range<usize>,
    /// The length of the repeat around this one: the longest stretch that these places share
    /// with a place outside them, or 0 when they share none.
    pub(super) around: usize,
}

/// Every stretch that occurs at more than one place and cannot be made longer at its end
/// without losing one.
fn repeats(shared: &[usize]) -> Vec<Repeat> {
    let mut found: Vec<Repeat> = Vec::new();
    // The stretches that are still open, shortest first, each with where its places begin.
    let mut open: Vec<(usize, usize)> = Vec::new();
    for at in 1..=shared.len() {
        let here = shared.get(at).copied().unwrap_or(0);
        let mut begins = at - 1;
        while let Some((length, from)) = open.pop_if(|(length, _)| *length > here) {
            let around = here.max(open.last().map_or(0, |(length, _)| *length));
            found.push(Repeat {
                length,
                among: from..at,
                around,
            });
            begins = from;
        }
        if here > 0 && open.last().is_none_or(|(length, _)| *length < here) {
            open.push((here, begins));
        }
    }
    found
}

/// How many places of repeats are looked at in one run.
///
/// tradeoff: a text that repeats itself throughout, as a generated table does, has as many
/// repeats as places and each at nearly every place. The repeats of the most tokens are looked
/// at first, and those past this bound are not looked at, so such a run can miss its smaller
/// runs of statements.
const MOST_PLACES: usize = 4_000_000;

/// The places among `starts` where a run of `length` can be without two sharing a statement,
/// taking the first of any two that would.
fn apart(mut starts: Vec<usize>, length: usize) -> Vec<usize> {
    starts.sort_unstable();
    let mut free_from = 0;
    starts.retain(|start| {
        let kept = *start >= free_from;
        if kept {
            free_from = start + length;
        }
        kept
    });
    starts
}

/// Every run of two or more statements that occurs in at least `min_copies` places and holds
/// at least `min_tokens` tokens, by outline. Whether the places are copies is for their names
/// to say (`groups`).
///
/// invariant: the copies of a group share no statement. In `a; a; a; a` the run `a; a` occurs
/// twice, not three times.
/// invariant: a run is listed with every place it occurs, and so are the runs inside it that
/// occur in more places, or that are what is left when its first statement is taken away.
/// Which of them is reported is for the nesting to say (`nesting`).
/// invariant: a run that repeats itself is listed once, as the fewest periods of it that are
/// large enough (`periods`).
pub(super) fn run_groups(files: &[FileFragments], settings: &Settings) -> Vec<Group> {
    let text = Text::of(files);
    let sorted = sorted_places(&text.symbols);
    let shared = shared_with_previous(&text.symbols, &sorted);
    let places = Places::of(&text.symbols, &sorted);
    // How many periods of a run hold enough tokens. Every period holds as many as the first.
    let periods_needed = |first: Range<usize>| {
        let tokens = text.tokens(first).max(1);
        settings.min_tokens.div_ceil(tokens).max(1)
    };
    let mut large: Vec<(usize, Repeat)> = repeats(&shared)
        .into_iter()
        .filter(|repeat| repeat.length >= SHORTEST_RUN && repeat.among.len() >= settings.min_copies)
        .filter_map(|repeat| places.listed(repeat, periods_needed))
        .map(|repeat| {
            let start = sorted[repeat.among.start];
            (text.tokens(start..start + repeat.length), repeat)
        })
        .filter(|(tokens, _)| *tokens >= settings.min_tokens)
        .collect();
    large.sort_by(|(a, first), (b, second)| {
        b.cmp(a).then(first.among.start.cmp(&second.among.start))
    });
    let mut looked_at = 0_usize;
    large
        .into_iter()
        .take_while(|(_, repeat)| {
            looked_at += repeat.among.len();
            looked_at <= MOST_PLACES
        })
        .filter_map(|(tokens, repeat)| {
            let starts = apart(sorted[repeat.among].to_vec(), repeat.length);
            let copies: Vec<Occurrence> = starts
                .into_iter()
                .filter_map(|start| text.occurrence(files, start..start + repeat.length))
                .collect();
            (copies.len() >= settings.min_copies).then_some(Group { tokens, copies })
        })
        .collect()
}
