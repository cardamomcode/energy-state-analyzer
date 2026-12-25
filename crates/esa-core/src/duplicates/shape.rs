//! # Shape
//!
//! What makes two pieces of code the same: the fingerprint of a piece.

use std::collections::HashMap;

use esa_grammars::{Node, ParsedSource};

use super::marks::Marks;
use crate::traversal::{Step, walk};

/// The fingerprint of a piece of code's shape: equal for two pieces that differ only in their
/// names and literals, used consistently.
///
/// invariant: `a = b + b` and `x = y + y` have the same shape, and `x = y + z` has another. A
/// name is identified by where it first occurs in the piece, so a piece that uses one name twice
/// does not match a piece that uses two.
/// decision: 128 bits, so that two different shapes sharing a fingerprint is not a case the
/// report has to guard against by keeping every tree in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Shape(u128);

/// What marks the start and the end of a node with children in a shape, so that `(a b) c` and
/// `a (b c)` differ.
const OPEN: u64 = u64::MAX;
const CLOSE: u64 = u64::MAX - 1;

/// The numbers of the two running hashes: where each starts, what each is multiplied by, and
/// how far the second is turned before a value is mixed in, so that the two do not agree on a
/// pair of shapes by the same accident.
const FIRST_START: u64 = 0xcbf2_9ce4_8422_2325;
const FIRST_FACTOR: u64 = 0x0000_0100_0000_01b3;
const SECOND_START: u64 = 0x9e37_79b9_7f4a_7c15;
const SECOND_FACTOR: u64 = 0xff51_afd7_ed55_8ccd;
const SECOND_TURN: u32 = 23;

/// Two running hashes that together make a `Shape`.
struct Mixer {
    first: u64,
    second: u64,
}

impl Mixer {
    const START: Self = Self {
        first: FIRST_START,
        second: SECOND_START,
    };

    fn add(&mut self, value: u64) {
        self.first = (self.first ^ value).wrapping_mul(FIRST_FACTOR);
        self.second = (self.second.rotate_left(SECOND_TURN) ^ value).wrapping_mul(SECOND_FACTOR);
    }

    fn shape(&self) -> Shape {
        Shape((u128::from(self.first) << u64::BITS) | u128::from(self.second))
    }
}

/// The shape of the code under `root`.
pub(super) fn shape_of(parsed: &ParsedSource, root: Node, marks: &Marks) -> Shape {
    let mut mixer = Mixer::START;
    let mut names: HashMap<&[u16], u64> = HashMap::new();
    let mut steps = walk(root);
    while let Some(step) = steps.next() {
        match step {
            Step::Enter(node) if marks.left_out.contains(&node.id()) => steps.skip_children(),
            Step::Enter(node) => {
                mixer.add(u64::from(node.kind_id()));
                if marks.is_name(node) {
                    let next = names.len() as u64;
                    mixer.add(*names.entry(parsed.units_of(node)).or_insert(next));
                    steps.skip_children();
                } else if node.child_count() > 0 {
                    mixer.add(OPEN);
                }
            }
            Step::Leave(node) if node.child_count() > 0 && !marks.is_opaque(node) => {
                mixer.add(CLOSE);
            }
            Step::Leave(_) => {}
        }
    }
    mixer.shape()
}
