//! A compact map from IRIs to a few flags.

use std::{collections::hash_map::RandomState, fmt, hash::BuildHasher, marker::PhantomData, str};

use hashbrown::HashTable;

/// Flags that fit in one byte.
pub(super) trait Flags: Copy + Default {
    /// The flags as a byte.
    fn to_byte(self) -> u8;

    /// The flags that [`to_byte`](Self::to_byte) made `byte` of.
    fn from_byte(byte: u8) -> Self;
}

/// Each IRI once, with its flags.
///
/// All IRIs stand in one buffer, one record after the other: the flags, the
/// length and the text. The index has only the position of each record. A
/// `HashMap<Iri<String>, _>` takes three to four times as much, for the
/// allocation of each IRI and the pointers to it.
#[derive(Clone)]
pub(super) struct IriTable<F> {
    // bounded: the IRIs of one document that its owner records.
    records: Vec<u8>,
    // bounded: one position for each record.
    index: HashTable<Position>,
    hasher: RandomState,
    flags: PhantomData<F>,
}

impl<F: Flags> IriTable<F> {
    /// The number of IRIs.
    pub(super) fn len(&self) -> usize {
        self.index.len()
    }

    /// Whether there is no IRI.
    pub(super) fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The flags of `iri`; the default ones when it is not in the table.
    pub(super) fn get(&self, iri: &str) -> F {
        self.position(iri).map_or_else(F::default, |position| {
            F::from_byte(self.records[position.offset()])
        })
    }

    /// Replaces the flags of `iri`, which are the default ones when it is
    /// new.
    pub(super) fn update(&mut self, iri: &str, change: impl FnOnce(F) -> F) {
        let hash = self.hasher.hash_one(iri);
        if let Some(position) = self.find(hash, iri) {
            let flags = &mut self.records[position.offset()];
            *flags = change(F::from_byte(*flags)).to_byte();
        } else {
            self.insert(hash, iri, change(F::default()));
        }
    }

    /// The memory of the buffer and of the index.
    pub(super) fn bytes(&self) -> usize {
        self.records.capacity() + self.index.allocation_size()
    }

    /// Every IRI with its flags, in the order in which they came.
    pub(super) fn iter(&self) -> impl Iterator<Item = (&str, F)> {
        let mut rest = self.records.as_slice();
        std::iter::from_fn(move || {
            let (record, after) = Record::split(rest)?;
            rest = after;
            Some((record.text(), F::from_byte(record.flags)))
        })
    }

    fn position(&self, iri: &str) -> Option<Position> {
        // Many tables are empty, and a lookup in a scope asks each of them.
        if self.is_empty() {
            return None;
        }
        self.find(self.hasher.hash_one(iri), iri)
    }

    fn find(&self, hash: u64, iri: &str) -> Option<Position> {
        let same = |position: &Position| position.iri(&self.records) == iri.as_bytes();
        self.index.find(hash, same).copied()
    }

    fn insert(&mut self, hash: u64, iri: &str, flags: F) {
        let position = Position::new(self.records.len());
        self.make_room(Record::HEADER + iri.len());
        self.records.push(flags.to_byte());
        Record::push_length(&mut self.records, iri.len());
        self.records.extend_from_slice(iri.as_bytes());
        let Self {
            records,
            index,
            hasher,
            ..
        } = self;
        let rehash = |position: &Position| hasher.hash_one(position.text(records));
        index.insert_unique(hash, position, rehash);
    }

    /// Grows the buffer by a quarter: the table is kept for long and does not
    /// grow after its document is read, so what is left over is small.
    fn make_room(&mut self, bytes: usize) {
        if self.records.capacity() - self.records.len() < bytes {
            self.records
                .reserve_exact(bytes.max(self.records.len() / 4));
        }
    }
}

impl<F> Default for IriTable<F> {
    fn default() -> Self {
        Self {
            records: Vec::new(),
            index: HashTable::new(),
            hasher: RandomState::new(),
            flags: PhantomData,
        }
    }
}

/// The same IRIs with the same flags, in any order.
impl<F: Flags + PartialEq> PartialEq for IriTable<F> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self
                .iter()
                .all(|(iri, flags)| other.position(iri).is_some() && other.get(iri) == flags)
    }
}

impl<F: Flags + Eq> Eq for IriTable<F> {}

impl<F: Flags + fmt::Debug> fmt::Debug for IriTable<F> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

/// Where a record begins. Five bytes reach a terabyte.
#[derive(Clone, Copy)]
struct Position([u8; 5]);

impl Position {
    /// # Panics
    ///
    /// When the IRIs before it take more than a terabyte.
    fn new(offset: usize) -> Self {
        let bytes = (offset as u64).to_le_bytes();
        let (kept, rest) = bytes.split_first_chunk().expect("eight bytes");
        assert!(
            rest == [0; 3],
            "the IRIs of one document take over a terabyte"
        );
        Self(*kept)
    }

    fn offset(self) -> usize {
        let mut bytes = [0; 8];
        bytes[..self.0.len()].copy_from_slice(&self.0);
        usize::try_from(u64::from_le_bytes(bytes)).expect("a position in a buffer in memory")
    }

    fn record(self, records: &[u8]) -> Record<'_> {
        let (record, _) = Record::split(&records[self.offset()..]).expect("a whole record");
        record
    }

    fn iri(self, records: &[u8]) -> &[u8] {
        self.record(records).iri
    }

    fn text(self, records: &[u8]) -> &str {
        self.record(records).text()
    }
}

/// One IRI with its flags, as it stands in the buffer.
struct Record<'a> {
    flags: u8,
    iri: &'a [u8],
}

impl<'a> Record<'a> {
    /// The most that stands before the text: the flags, and a length of 64
    /// bits in groups of seven.
    const HEADER: usize = 1 + 10;

    /// The first record of `records`, and what follows it.
    fn split(records: &'a [u8]) -> Option<(Self, &'a [u8])> {
        let (&flags, mut rest) = records.split_first()?;
        let mut length = 0;
        let mut shift = 0;
        loop {
            let (&group, after) = rest.split_first()?;
            rest = after;
            length |= usize::from(group & 0x7f) << shift;
            shift += 7;
            if group < 0x80 {
                break;
            }
        }
        let (iri, rest) = rest.split_at_checked(length)?;
        Some((Self { flags, iri }, rest))
    }

    /// Writes `length`, seven bits in a byte, the lowest first. A set eighth
    /// bit says that more follow.
    fn push_length(records: &mut Vec<u8>, mut length: usize) {
        loop {
            let [group, ..] = length.to_le_bytes();
            length >>= 7;
            if length == 0 {
                records.push(group);
                break;
            }
            records.push(group | 0x80);
        }
    }

    fn text(&self) -> &'a str {
        str::from_utf8(self.iri).expect("the text of an IRI")
    }
}
