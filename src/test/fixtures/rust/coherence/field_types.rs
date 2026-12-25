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

// A reference to a type is about the type: this block is `Group` again, with its fields.
impl<'a> IntoIterator for &'a Group {
    type Item = &'a Occurrence;
    type IntoIter = std::slice::Iter<'a, Occurrence>;

    fn into_iter(self) -> Self::IntoIter {
        self.copies.iter()
    }
}

// A type declared once per platform holds the fields of each declaration.
#[cfg(unix)]
pub struct Handle {
    pub descriptor: i32,
}

#[cfg(windows)]
pub struct Handle {
    pub descriptor: isize,
    pub ranked: Ranked<usize>,
}

impl Handle {
    pub fn is_open(&self) -> bool {
        self.descriptor >= 0
    }
}

// An alias stands for the type it names, so `Batch` holds what `Pending` holds.
pub struct Pending<T> {
    pub waiting: Vec<T>,
    pub handle: Handle,
}

pub type Batch = Pending<u8>;

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }
}

// A field written with an alias holds the type the alias stands for.
pub type Chosen = Option<Verdict>;

pub struct Review {
    pub outcome: Chosen,
    pub marks: Marks,
}

impl Review {
    pub fn is_decided(&self) -> bool {
        self.outcome.is_some()
    }
}

// A type a macro declares has no declaration to read, but a block without a trait can only be
// written for a type of the crate, so the `Marks` field above holds this type.
bitflags! {
    pub struct Marks: u8 {
        const URGENT = 1;
    }
}

impl Marks {
    pub fn is_urgent(&self) -> bool {
        self.contains(Self::URGENT)
    }
}
