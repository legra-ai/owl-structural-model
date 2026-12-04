//! Canonical owned cardinalities do not need a second allocation.

use std::cmp::Ordering;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use owl_structural_model::{Cardinality, StructuralModelError};
use serde::Deserialize;
use serde::de::value::{Error as ValueError, StringDeserializer};

const LARGE_DIGITS: usize = 1024 * 1024;

fn construct(value: String) -> Cardinality {
    Cardinality::try_new(value).unwrap()
}

fn deserialize_owned(value: String) -> Cardinality {
    Cardinality::deserialize(StringDeserializer::<ValueError>::new(value)).unwrap()
}

fn assert_small_owned_buffers(make: fn(String) -> Cardinality) {
    // bounded: five fixed canonical values, including normalized zero.
    let mut replaced = Vec::new();
    for digits in ["0", "1", "9", "42", "18446744073709551616000000000"] {
        let input = digits.to_owned();
        let original = input.as_ptr();
        let result = make(input);
        assert_eq!(result.as_str(), digits);
        if result.as_str().as_ptr() != original {
            replaced.push(digits);
        }
    }
    assert!(
        replaced.is_empty(),
        "already-canonical owned buffers were replaced: {replaced:?}"
    );
}

fn assert_large_owned_buffer(make: fn(String) -> Cardinality) {
    // bounded: exactly one MiB of ASCII digits in one constructor input.
    let mut input = String::with_capacity(LARGE_DIGITS);
    input.push('1');
    input.extend(std::iter::repeat_n('7', LARGE_DIGITS - 1));
    let original = input.as_ptr();
    let result = make(input);
    assert_eq!(result.as_str().len(), LARGE_DIGITS);
    assert_eq!(result.as_str().as_bytes()[0], b'1');
    assert!(
        result.as_str().as_bytes()[1..]
            .iter()
            .all(|byte| *byte == b'7')
    );
    assert_eq!(
        result.as_str().as_ptr(),
        original,
        "one MiB of already-canonical owned digits must not be copied"
    );
}

#[test]
fn canonical_owned_strings_reuse_the_constructor_input_allocation() {
    assert_small_owned_buffers(construct);
}

#[test]
fn canonical_mebibyte_reuses_the_constructor_input_allocation() {
    assert_large_owned_buffer(construct);
}

#[test]
fn owned_string_deserialization_reuses_small_canonical_input_allocations() {
    assert_small_owned_buffers(deserialize_owned);
}

#[test]
fn owned_string_deserialization_reuses_the_canonical_mebibyte_allocation() {
    assert_large_owned_buffer(deserialize_owned);
}

#[test]
fn ownership_shortcut_still_validates_every_byte_and_retains_error_input() {
    // bounded: invalid ASCII suffixes and a non-ASCII decimal-looking suffix.
    for invalid in ["12x", "0x", "1١"] {
        let error = Cardinality::try_new(invalid.to_owned()).unwrap_err();
        let StructuralModelError::InvalidFormat {
            kind,
            value,
            message,
        } = error
        else {
            panic!("expected cardinality format validation");
        };
        assert_eq!(kind, "cardinality");
        assert_eq!(value, invalid);
        assert_eq!(message, "requires nonnegative ASCII decimal digits");
        let error =
            Cardinality::deserialize(StringDeserializer::<ValueError>::new(invalid.to_owned()))
                .unwrap_err();
        assert!(error.to_string().contains(message));
        assert!(error.to_string().ends_with(&format!("(got: {invalid})")));
    }
}

fn hash(value: &Cardinality) -> u64 {
    let mut state = DefaultHasher::new();
    value.hash(&mut state);
    state.finish()
}

#[test]
fn large_noncanonical_inputs_keep_compact_normalized_values_and_wire_output() {
    for make in [construct, deserialize_owned] {
        for suffix in ["", "42"] {
            // bounded: each noncanonical normalization input is exactly one MiB.
            let mut input = "0".repeat(LARGE_DIGITS - suffix.len());
            input.push_str(suffix);
            let result = make(input);
            let expected = if suffix.is_empty() { "0" } else { "42" };
            let canonical = Cardinality::try_new(expected).unwrap();
            assert_eq!(result.as_str(), expected);
            assert_eq!(result, canonical);
            assert_eq!(result.cmp(&canonical), Ordering::Equal);
            assert_eq!(hash(&result), hash(&canonical));
            let json = serde_json::to_string(&result).unwrap();
            let binary = postcard::to_allocvec(&result).unwrap();
            assert_eq!(json, serde_json::to_string(expected).unwrap());
            assert_eq!(binary, postcard::to_allocvec(expected).unwrap());
            assert_eq!(
                serde_json::from_str::<Cardinality>(&json).unwrap(),
                canonical
            );
            assert_eq!(
                postcard::from_bytes::<Cardinality>(&binary).unwrap(),
                canonical
            );
            // No allocation-address requirement for normalized/shrunk inputs:
            // the implementation may compact the old caller's oversized buffer.
        }
    }
}
