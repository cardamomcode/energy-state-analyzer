//! # Shape
//!
//! What makes two pieces of code the same, as two fingerprints. The outline of a piece is its
//! syntax with every name and literal taken for the same one: `a = b + b`, `x = y + y`, and
//! `x = y + z` share an outline. The pattern of a piece is how it repeats its names: the first
//! two share a pattern, and the third, which uses three names where they use two, has another.
//! Two pieces are copies when they share both.
//!
//! decision: two fingerprints and not one. An outline is built from the outlines of a node's
//! children, so one walk gives every piece of a file its outline. A pattern depends on where the
//! piece starts, so it costs a walk of the piece, and it is asked for only where outlines
//! already agree (`groups`). A fingerprint of both at once would walk every piece of every
//! file, which on a deeply nested tree is the square of its size.

/// A fingerprint: the outline of a piece of code, or the pattern of its names.
///
/// decision: 128 bits, so that two different pieces sharing a fingerprint is not a case the
/// report has to guard against by keeping every tree in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Shape(u128);

/// What marks the start and the end of a node with children in an outline, so that `(a b) c`
/// and `a (b c)` differ, and what stands for any name or literal.
const OPEN: u64 = u64::MAX;
const CLOSE: u64 = u64::MAX - 1;
const NAME: u64 = u64::MAX - 2;

/// The numbers of the two running hashes: where each starts, what each is multiplied by, and
/// how far the second is turned before a value is mixed in, so that the two do not agree on a
/// pair of shapes by the same accident.
const FIRST_START: u64 = 0xcbf2_9ce4_8422_2325;
const FIRST_FACTOR: u64 = 0x0000_0100_0000_01b3;
const SECOND_START: u64 = 0x9e37_79b9_7f4a_7c15;
const SECOND_FACTOR: u64 = 0xff51_afd7_ed55_8ccd;
const SECOND_TURN: u32 = 23;

/// Two running hashes that together make a `Shape`.
pub(super) struct Mixer {
    first: u64,
    second: u64,
}

impl Mixer {
    pub(super) const START: Self = Self {
        first: FIRST_START,
        second: SECOND_START,
    };

    pub(super) fn add(&mut self, value: u64) {
        self.first = (self.first ^ value).wrapping_mul(FIRST_FACTOR);
        self.second = (self.second.rotate_left(SECOND_TURN) ^ value).wrapping_mul(SECOND_FACTOR);
    }

    fn add_shape(&mut self, shape: Shape) {
        // The two halves of the fingerprint, each as one value.
        self.add((shape.0 >> u64::BITS) as u64);
        self.add(shape.0 as u64);
    }

    pub(super) fn shape(&self) -> Shape {
        Shape((u128::from(self.first) << u64::BITS) | u128::from(self.second))
    }
}

/// The outline of a node, while its children are still being read.
pub(super) struct Outline(Mixer);

impl Outline {
    /// The outline of a node of this kind, before any child.
    pub(super) fn of_kind(kind: u16) -> Self {
        let mut mixer = Mixer::START;
        mixer.add(u64::from(kind));
        mixer.add(OPEN);
        Self(mixer)
    }

    /// The outline of a name or a literal of this kind, whatever its text.
    pub(super) fn of_name(kind: u16) -> Shape {
        let mut mixer = Mixer::START;
        mixer.add(u64::from(kind));
        mixer.add(NAME);
        mixer.shape()
    }

    /// The outline of a keyword, an operator, or punctuation, which is its kind.
    pub(super) fn of_token(kind: u16) -> Shape {
        let mut mixer = Mixer::START;
        mixer.add(u64::from(kind));
        mixer.shape()
    }

    /// Add the next child.
    pub(super) fn child(&mut self, outline: Shape) {
        self.0.add_shape(outline);
    }

    /// The outline of the node, after its last child.
    pub(super) fn closed(mut self) -> Shape {
        self.0.add(CLOSE);
        self.0.shape()
    }
}
