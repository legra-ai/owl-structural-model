//! Checked deserialization preserves names exposed by Serde serialization.

use std::fmt::Debug;

use iri_rfc3987::Iri;
use owl_structural_model::{
    Annotation, AnnotationValue, KeyProperties, ObjectPropertyExpression, OntologyId,
    OntologyPatch, OntologyPatchOperation,
};
use serde::de::{DeserializeOwned, Visitor};
use serde::ser::{Impossible, SerializeStruct};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Capture the root struct name without imposing another representation on fields.
struct StructName;
struct CapturedName(&'static str);

macro_rules! reject_unnamed {
    ($($method:ident($($argument:ident: $kind:ty),*) -> $result:ty;)*) => {
        $(
            fn $method(self, $($argument: $kind),*) -> Result<$result, Self::Error> {
                Err(serde::ser::Error::custom("expected a named root struct"))
            }
        )*
    };
}

impl Serializer for StructName {
    type Ok = &'static str;
    type Error = serde_json::Error;
    type SerializeSeq = Impossible<Self::Ok, Self::Error>;
    type SerializeTuple = Impossible<Self::Ok, Self::Error>;
    type SerializeTupleStruct = Impossible<Self::Ok, Self::Error>;
    type SerializeTupleVariant = Impossible<Self::Ok, Self::Error>;
    type SerializeMap = Impossible<Self::Ok, Self::Error>;
    type SerializeStruct = CapturedName;
    type SerializeStructVariant = Impossible<Self::Ok, Self::Error>;

    reject_unnamed! {
        serialize_bool(_value: bool) -> Self::Ok;
        serialize_i8(_value: i8) -> Self::Ok;
        serialize_i16(_value: i16) -> Self::Ok;
        serialize_i32(_value: i32) -> Self::Ok;
        serialize_i64(_value: i64) -> Self::Ok;
        serialize_i128(_value: i128) -> Self::Ok;
        serialize_u8(_value: u8) -> Self::Ok;
        serialize_u16(_value: u16) -> Self::Ok;
        serialize_u32(_value: u32) -> Self::Ok;
        serialize_u64(_value: u64) -> Self::Ok;
        serialize_u128(_value: u128) -> Self::Ok;
        serialize_f32(_value: f32) -> Self::Ok;
        serialize_f64(_value: f64) -> Self::Ok;
        serialize_char(_value: char) -> Self::Ok;
        serialize_str(_value: &str) -> Self::Ok;
        serialize_bytes(_value: &[u8]) -> Self::Ok;
        serialize_none() -> Self::Ok;
        serialize_unit() -> Self::Ok;
        serialize_unit_struct(_name: &'static str) -> Self::Ok;
        serialize_unit_variant(_name: &'static str, _index: u32, _variant: &'static str) -> Self::Ok;
        serialize_seq(_length: Option<usize>) -> Self::SerializeSeq;
        serialize_tuple(_length: usize) -> Self::SerializeTuple;
        serialize_tuple_struct(_name: &'static str, _length: usize) -> Self::SerializeTupleStruct;
        serialize_tuple_variant(_name: &'static str, _index: u32, _variant: &'static str, _length: usize) -> Self::SerializeTupleVariant;
        serialize_map(_length: Option<usize>) -> Self::SerializeMap;
        serialize_struct_variant(_name: &'static str, _index: u32, _variant: &'static str, _length: usize) -> Self::SerializeStructVariant;
    }

    fn serialize_some<T: Serialize + ?Sized>(self, _value: &T) -> Result<Self::Ok, Self::Error> {
        Err(serde::ser::Error::custom("expected a named root struct"))
    }

    fn serialize_newtype_struct<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(serde::ser::Error::custom("expected a named root struct"))
    }

    fn serialize_newtype_variant<T: Serialize + ?Sized>(
        self,
        _name: &'static str,
        _index: u32,
        _variant: &'static str,
        _value: &T,
    ) -> Result<Self::Ok, Self::Error> {
        Err(serde::ser::Error::custom("expected a named root struct"))
    }

    fn serialize_struct(
        self,
        name: &'static str,
        _length: usize,
    ) -> Result<Self::SerializeStruct, Self::Error> {
        Ok(CapturedName(name))
    }
}

impl SerializeStruct for CapturedName {
    type Ok = &'static str;
    type Error = serde_json::Error;

    fn serialize_field<T: Serialize + ?Sized>(
        &mut self,
        _key: &'static str,
        _value: &T,
    ) -> Result<(), Self::Error> {
        Ok(())
    }

    fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(self.0)
    }
}

/// A name-bearing format can retain a struct name alongside a JSON field body.
struct NamedJson {
    name: &'static str,
    body: String,
}

impl NamedJson {
    fn serialize(value: &impl Serialize) -> Self {
        Self {
            name: value.serialize(StructName).unwrap(),
            body: serde_json::to_string(value).unwrap(),
        }
    }

    fn deserialize<'de, T: Deserialize<'de>>(&'de self) -> Result<T, serde_json::Error> {
        let mut fields = serde_json::Deserializer::from_str(&self.body);
        let decoded = T::deserialize(NamedDeserializer {
            expected: self.name,
            fields: &mut fields,
        })?;
        fields.end()?;
        Ok(decoded)
    }
}

struct NamedDeserializer<D> {
    expected: &'static str,
    fields: D,
}

impl<'de, D: Deserializer<'de>> Deserializer<'de> for NamedDeserializer<D> {
    type Error = D::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        Err(serde::de::Error::custom("expected a named root struct"))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        requested: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        if requested != self.expected {
            return Err(serde::de::Error::custom(format!(
                "serialized struct {:?}, deserializer requested {:?}",
                self.expected, requested,
            )));
        }
        self.fields.deserialize_struct(requested, fields, visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf option unit unit_struct newtype_struct seq tuple
        tuple_struct map enum identifier ignored_any
    }
}

fn iri(value: &str) -> Iri<String> {
    Iri::parse(value).unwrap().into()
}

fn assert_named_round_trip<T: Serialize + DeserializeOwned + PartialEq + Debug>(
    value: &T,
    expected: &'static str,
) {
    let wire = NamedJson::serialize(value);
    assert_eq!(wire.name, expected, "the name comes from Serialize itself");
    assert_eq!(&wire.deserialize::<T>().unwrap(), value);
}

#[test]
fn key_properties_serialize_and_deserialize_the_same_struct_name() {
    let key = KeyProperties::try_new(
        vec![ObjectPropertyExpression::named(iri("urn:object"))],
        vec![iri("urn:data")],
    )
    .unwrap();
    assert_named_round_trip(&key, "KeyProperties");
}

#[test]
fn ontology_patch_serialize_and_deserialize_the_same_struct_name() {
    let patch: OntologyPatch = OntologyPatch::try_new(
        OntologyId::named(iri("urn:ontology")),
        vec![OntologyPatchOperation::AddImport {
            import_iri: iri("urn:import"),
        }],
    )
    .unwrap();
    assert_named_round_trip(&patch, "OntologyPatch");
}

#[test]
fn ontology_identity_is_a_working_checked_name_control() {
    let identity = OntologyId::versioned(iri("urn:ontology"), iri("urn:version"));
    assert_named_round_trip(&identity, "OntologyId");
}

#[derive(Serialize)]
#[serde(rename = "KeyProperties")]
struct KeyInput {
    object_properties: Vec<ObjectPropertyExpression>,
    data_properties: Vec<Iri<String>>,
}

#[derive(Serialize)]
#[serde(rename = "OntologyPatch")]
struct PatchInput {
    target: OntologyId,
    operations: Vec<OntologyPatchOperation>,
}

#[test]
fn matching_names_still_enforce_checked_constructor_invariants() {
    let empty_key = NamedJson::serialize(&KeyInput {
        object_properties: vec![],
        data_properties: vec![],
    });
    let error = empty_key.deserialize::<KeyProperties>().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("requires at least one key property")
    );

    let empty_patch = NamedJson::serialize(&PatchInput {
        target: OntologyId::anonymous(),
        operations: vec![],
    });
    let error = empty_patch.deserialize::<OntologyPatch>().unwrap_err();
    assert!(
        error
            .to_string()
            .contains("requires at least one operation")
    );
}

#[test]
fn named_patch_fields_can_still_borrow_payloads_from_the_wire() {
    let patch = OntologyPatch::<&str, &str>::try_new(
        OntologyId::anonymous(),
        vec![OntologyPatchOperation::AddAnnotation {
            annotation: Annotation::new(iri("urn:label"), AnnotationValue::Literal("borrowed")),
        }],
    )
    .unwrap();
    let wire = NamedJson::serialize(&patch);
    let decoded: OntologyPatch<&str, &str> = wire.deserialize().unwrap();
    let OntologyPatchOperation::AddAnnotation { annotation } = &decoded.operations()[0] else {
        panic!("expected annotation operation");
    };
    let AnnotationValue::Literal(text) = annotation.value() else {
        panic!("expected literal payload");
    };
    assert_eq!(*text, "borrowed");
    let start = wire.body.as_ptr() as usize;
    let end = start + wire.body.len();
    assert!(text.as_ptr() as usize >= start && text.as_ptr() as usize + text.len() <= end);
}
