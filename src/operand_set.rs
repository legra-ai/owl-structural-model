//! Unordered structural identity without imposing payload traits at construction.

use crate::{OperandList, StructuralModelError};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Deref;

/// An unordered OWL structural association.
/// Equality and hashing ignore order and repeated equal members. Iteration and
/// Serde preserve source occurrences; they do not define a canonical encoding.
/// `MIN` checks functional-syntax occurrence arity, which permits repetitions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperandSet<T, const MIN: usize = 0>(OperandList<T, MIN>);
impl<T, const MIN: usize> OperandSet<T, MIN> {
    /// Validate structural occurrence arity without evaluating members.
    /// # Errors
    /// Returns a structural error when fewer than `MIN` occurrences are supplied.
    pub fn try_new(items: Vec<T>) -> Result<Self, StructuralModelError> {
        Ok(Self(OperandList::try_new(items)?))
    }
    /// Return source occurrences, without claiming a canonical order.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }

    fn member_index(&self, member: &T) -> Option<usize>
    where
        T: PartialEq,
    {
        let (chunks, remainder) = self.as_slice().as_chunks::<4>();
        for (index, chunk) in chunks.iter().enumerate() {
            // Return immediately: eagerly comparing the rest of a matching
            // group repeats expensive equality for recursive duplicates.
            if chunk[0] == *member {
                return Some(index * 4);
            }
            if chunk[1] == *member {
                return Some(index * 4 + 1);
            }
            if chunk[2] == *member {
                return Some(index * 4 + 2);
            }
            if chunk[3] == *member {
                return Some(index * 4 + 3);
            }
        }
        remainder
            .iter()
            .position(|candidate| candidate == member)
            .map(|index| self.len() - remainder.len() + index)
    }
}
impl<T> OperandSet<T, 0> {
    /// Create a possibly empty unordered association.
    #[must_use]
    pub fn new(items: Vec<T>) -> Self {
        Self(OperandList::new(items))
    }
}
impl<T, const MIN: usize> Deref for OperandSet<T, MIN> {
    type Target = [T];
    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}
impl<'a, T, const MIN: usize> IntoIterator for &'a OperandSet<T, MIN> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}
impl<T: PartialEq, const MIN: usize> PartialEq for OperandSet<T, MIN> {
    fn eq(&self, other: &Self) -> bool {
        const WORD_BITS: usize = usize::BITS as usize;
        if self.is_empty() || other.is_empty() {
            return self.is_empty() && other.is_empty();
        }

        // One distinct member must match every source occurrence on the other
        // side. Reject the first different occurrence without a witness bitmap.
        match (self.as_slice(), other.as_slice()) {
            ([member], others) | (others, [member]) => {
                return others.iter().all(|candidate| candidate == member);
            }
            _ => {}
        }

        let word_count = other.len().div_ceil(WORD_BITS);
        let mut inline = [0_usize; 1];
        // bounded: one witness bit per occurrence in the caller-budgeted RHS.
        // Small associations stay on the stack, including binary recursive nodes.
        let mut heap = Vec::new();
        let witnessed = if word_count == 1 {
            &mut inline[..]
        } else {
            heap.resize(word_count, 0_usize);
            heap.as_mut_slice()
        };

        for member in self {
            let Some(index) = other.member_index(member) else {
                return false;
            };
            // A successful match also proves reverse membership by PartialEq's
            // symmetry. Reuse it instead of recursively comparing it again.
            witnessed[index / WORD_BITS] |= 1 << (index % WORD_BITS);
        }
        other.iter().enumerate().all(|(index, member)| {
            witnessed[index / WORD_BITS] & (1 << (index % WORD_BITS)) != 0 || self.contains(member)
        })
    }
}
impl<T: Eq, const MIN: usize> Eq for OperandSet<T, MIN> {}
impl<T: Hash, const MIN: usize> Hash for OperandSet<T, MIN> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_unordered(self.as_slice(), state);
    }
}
/// Exactly two unordered source occurrences, including a repeated property.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UnorderedPair<T>([T; 2]);
impl<T> UnorderedPair<T> {
    /// Construct an unordered pair with type-checked arity.
    #[must_use]
    pub fn new(first: T, second: T) -> Self {
        Self([first, second])
    }
    /// Return both source occurrences.
    #[must_use]
    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}
impl<T: PartialEq> PartialEq for UnorderedPair<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.0[0] == other.0[0] && self.0[1] == other.0[1])
            || (self.0[0] == other.0[1] && self.0[1] == other.0[0])
    }
}
impl<T: Eq> Eq for UnorderedPair<T> {}
impl<T: Hash> Hash for UnorderedPair<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_unordered(&self.0, state);
    }
}
fn hash_unordered<T: Hash, H: Hasher>(members: &[T], state: &mut H) {
    // bounded: one digest per occurrence in this caller-budgeted structural value.
    let mut hashes: Vec<u64> = members
        .iter()
        .map(|member| {
            let mut digest = DefaultHasher::new();
            member.hash(&mut digest);
            digest.finish()
        })
        .collect();
    hashes.sort_unstable();
    hashes.dedup();
    hashes.hash(state);
}
