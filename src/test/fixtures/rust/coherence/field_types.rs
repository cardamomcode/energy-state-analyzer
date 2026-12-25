// Types related only by what they hold: no method of one names the other, so the declarations
// are the evidence. One family, no finding.
use std::ops::Range;

pub struct Occurrence {
    pub file: String,
    pub span: Range<usize>,
}

pub struct Group {
    pub tokens: usize,
    pub copies: Vec<Occurrence>,
}

// A variant's payload relates the enum to the type it carries.
pub enum Verdict {
    Clean,
    Repeated(Group),
}

// A generic type is one class across its `impl` blocks, whatever arguments they are written with.
pub struct Ranked<T> {
    pub rank: usize,
    pub item: T,
    pub verdict: Option<Box<Verdict>>,
}

impl Occurrence {
    fn place(&self) -> (&str, usize, usize) {
        (&self.file, self.span.start, self.span.end)
    }
}

impl Group {
    pub fn repeated_tokens(&self) -> usize {
        self.tokens * (self.copies.len() - 1)
    }
}

impl Verdict {
    pub fn is_clean(&self) -> bool {
        matches!(self, Self::Clean)
    }
}

impl<T> Ranked<T> {
    pub fn outranks(&self, other: usize) -> bool {
        self.rank < other
    }
}

impl Ranked<usize> {
    pub fn total(&self) -> usize {
        self.rank + self.item
    }
}
