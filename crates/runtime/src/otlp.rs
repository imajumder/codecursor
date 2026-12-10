//! OTLP/HTTP JSON decoding for the traces signal.
//!
//! The wire shapes follow the OpenTelemetry Protocol JSON mapping. 64-bit
//! values arrive as decimal strings and are parsed as integers, never through
//! floating point. Attribute values are typed and bounded; sensitive keys are
//! redacted before anything is stored.

use std::collections::BTreeMap;

use serde::de::Error as DeError;
use serde::{Deserialize, Deserializer, Serialize};

use crate::model::{
    AttributeValue, MAX_ATTRIBUTES, MAX_ATTRIBUTE_BYTES, MAX_ATTRIBUTE_DEPTH, MAX_PAYLOAD_BYTES,
};
use crate::{Result, RuntimeError};

/// An unsigned 64-bit value encoded as a decimal string (or, leniently, an
/// integer JSON number) without precision loss.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnixNanos(pub u64);

impl<'de> Deserialize<'de> for UnixNanos {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match &value {
            serde_json::Value::String(text) => text
                .parse::<u64>()
                .map(UnixNanos)
                .map_err(|_| D::Error::custom("invalid 64-bit unsigned value")),
            serde_json::Value::Number(number) => number
                .as_u64()
                .map(UnixNanos)
                .ok_or_else(|| D::Error::custom("64-bit value must be an unsigned integer")),
            serde_json::Value::Null => Ok(UnixNanos(0)),
            _ => Err(D::Error::custom("64-bit value must be a decimal string")),
        }
    }
}

impl serde::Serialize for UnixNanos {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

/// A signed 64-bit OTLP integer value (`intValue`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OtlpInt(pub i64);

impl<'de> Deserialize<'de> for OtlpInt {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        match &value {
            serde_json::Value::String(text) => text
                .parse::<i64>()
                .map(OtlpInt)
                .map_err(|_| D::Error::custom("invalid 64-bit integer value")),
            serde_json::Value::Number(number) => number
                .as_i64()
                .map(OtlpInt)
                .ok_or_else(|| D::Error::custom("intValue must be a 64-bit integer")),
            _ => Err(D::Error::custom("intValue must be a decimal string")),
        }
    }
}

impl serde::Serialize for OtlpInt {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

/// `ExportTraceServiceRequest`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportTraceServiceRequest {
    #[serde(default)]
    pub resource_spans: Vec<ResourceSpans>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceSpans {
    #[serde(default)]
    pub resource: Option<Resource>,
    #[serde(default)]
    pub scope_spans: Vec<ScopeSpans>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    #[serde(default)]
    pub attributes: Vec<KeyValue>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScopeSpans {
    #[serde(default)]
    pub scope: Option<InstrumentationScope>,
    #[serde(default)]
    pub spans: Vec<OtlpSpan>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstrumentationScope {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtlpSpan {
    #[serde(default)]
    pub trace_id: String,
    #[serde(default)]
    pub span_id: String,
    #[serde(default)]
    pub parent_span_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub kind: i64,
    #[serde(default)]
    pub start_time_unix_nano: UnixNanos,
    #[serde(default)]
    pub end_time_unix_nano: UnixNanos,
    #[serde(default)]
    pub attributes: Vec<KeyValue>,
    #[serde(default)]
    pub status: Option<Status>,
    #[serde(default)]
    pub events: Vec<Event>,
    #[serde(default)]
    pub links: Vec<Link>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct KeyValue {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub value: Option<AnyValue>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnyValue {
    #[serde(default)]
    pub string_value: Option<String>,
    #[serde(default)]
    pub bool_value: Option<bool>,
    #[serde(default)]
    pub int_value: Option<OtlpInt>,
    #[serde(default)]
    pub double_value: Option<f64>,
    #[serde(default)]
    pub bytes_value: Option<String>,
    #[serde(default)]
    pub array_value: Option<ArrayValue>,
    #[serde(default)]
    pub kvlist_value: Option<KeyValueList>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct ArrayValue {
    #[serde(default)]
    pub values: Vec<AnyValue>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct KeyValueList {
    #[serde(default)]
    pub values: Vec<KeyValue>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Status {
    #[serde(default)]
    pub code: i64,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    #[serde(default)]
    pub time_unix_nano: UnixNanos,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub attributes: Vec<KeyValue>,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    #[serde(default)]
    pub trace_id: String,
    #[serde(default)]
    pub span_id: String,
    #[serde(default)]
    pub attributes: Vec<KeyValue>,
}

/// Parses an OTLP JSON traces payload, enforcing the payload size limit.
pub fn parse_request(text: &str) -> Result<ExportTraceServiceRequest> {
    if text.len() as u64 > MAX_PAYLOAD_BYTES {
        return Err(RuntimeError::Limit {
            limit: "payload bytes",
            value: MAX_PAYLOAD_BYTES.to_string(),
        });
    }
    Ok(serde_json::from_str::<ExportTraceServiceRequest>(text)?)
}

/// Attribute keys whose values are never stored.
const SENSITIVE: &[&str] = &[
    "authorization",
    "cookie",
    "token",
    "secret",
    "password",
    "api_key",
    "api-key",
    "apikey",
    "session",
    "credential",
    "private-key",
    "private_key",
];

pub fn is_sensitive(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE.iter().any(|pattern| lower.contains(pattern))
}

/// Converts one AnyValue into the typed domain value, bounded by depth.
pub fn attribute_value(value: &AnyValue, depth: usize) -> Result<AttributeValue> {
    if depth > MAX_ATTRIBUTE_DEPTH {
        return Err(RuntimeError::Limit {
            limit: "attribute depth",
            value: MAX_ATTRIBUTE_DEPTH.to_string(),
        });
    }
    if let Some(text) = &value.string_value {
        return Ok(AttributeValue::Str(text.clone()));
    }
    if let Some(flag) = value.bool_value {
        return Ok(AttributeValue::Bool(flag));
    }
    if let Some(number) = &value.int_value {
        return Ok(AttributeValue::Int(number.0));
    }
    if let Some(number) = value.double_value {
        return Ok(AttributeValue::Double(number));
    }
    if let Some(bytes) = &value.bytes_value {
        return Ok(AttributeValue::Bytes(bytes.clone()));
    }
    if let Some(array) = &value.array_value {
        let values = array
            .values
            .iter()
            .map(|entry| attribute_value(entry, depth + 1))
            .collect::<Result<Vec<_>>>()?;
        return Ok(AttributeValue::Array(values));
    }
    if let Some(list) = &value.kvlist_value {
        let mut values = Vec::with_capacity(list.values.len());
        for entry in &list.values {
            let inner = entry
                .value
                .as_ref()
                .map(|value| attribute_value(value, depth + 1))
                .transpose()?
                .unwrap_or(AttributeValue::Str(String::new()));
            values.push((entry.key.clone(), inner));
        }
        return Ok(AttributeValue::KvList(values));
    }
    Ok(AttributeValue::Str(String::new()))
}

fn encoded_size(value: &AttributeValue) -> usize {
    serde_json::to_string(value)
        .map(|text| text.len())
        .unwrap_or(usize::MAX)
}

/// Converts a key/value list into a bounded, redacted map.
pub fn attributes(values: &[KeyValue]) -> Result<BTreeMap<String, AttributeValue>> {
    attributes_with_policy(values, &[])
}

/// Converts a key/value list, dropping the keys the user excluded.
pub fn attributes_with_policy(
    values: &[KeyValue],
    exclude: &[String],
) -> Result<BTreeMap<String, AttributeValue>> {
    if values.len() > MAX_ATTRIBUTES {
        return Err(RuntimeError::Limit {
            limit: "attributes per span",
            value: MAX_ATTRIBUTES.to_string(),
        });
    }
    let excluded = |key: &str| {
        let lower = key.to_ascii_lowercase();
        exclude.iter().any(|pattern| {
            let pattern = pattern.to_ascii_lowercase();
            !pattern.is_empty() && lower.contains(&pattern)
        })
    };
    let mut map = BTreeMap::new();
    for entry in values {
        if entry.key.is_empty() || excluded(&entry.key) {
            continue;
        }
        let value = match &entry.value {
            Some(value) => attribute_value(value, 0)?,
            None => AttributeValue::Str(String::new()),
        };
        let value = if is_sensitive(&entry.key) {
            AttributeValue::Str("[redacted]".to_string())
        } else {
            value
        };
        if encoded_size(&value) > MAX_ATTRIBUTE_BYTES {
            return Err(RuntimeError::Limit {
                limit: "attribute bytes",
                value: MAX_ATTRIBUTE_BYTES.to_string(),
            });
        }
        map.insert(entry.key.clone(), value);
    }
    Ok(map)
}

/// First string attribute with this key, if present.
pub fn string_attribute<'a>(
    attributes: &'a BTreeMap<String, AttributeValue>,
    key: &str,
) -> Option<&'a str> {
    match attributes.get(key) {
        Some(AttributeValue::Str(text)) => Some(text.as_str()),
        _ => None,
    }
}

/// Serializes an attribute map for storage.
pub fn attributes_json(attributes: &BTreeMap<String, AttributeValue>) -> String {
    serde_json::to_string(attributes).unwrap_or_else(|_| "{}".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_64_bit_values_without_floats() {
        let nanos: UnixNanos = serde_json::from_str("\"1544712660000000000\"").expect("string");
        assert_eq!(nanos.0, 1_544_712_660_000_000_000);
        let nanos: UnixNanos = serde_json::from_str("1544712660000000000").expect("number");
        assert_eq!(nanos.0, 1_544_712_660_000_000_000);
        assert!(serde_json::from_str::<UnixNanos>("1.5").is_err());

        let number: OtlpInt = serde_json::from_str("\"-42\"").expect("int");
        assert_eq!(number.0, -42);
    }

    #[test]
    fn decodes_every_attribute_type() {
        let value: AnyValue = serde_json::from_str(r#"{"stringValue":"a"}"#).expect("string");
        assert_eq!(
            attribute_value(&value, 0).expect("value"),
            AttributeValue::Str("a".into())
        );
        let value: AnyValue = serde_json::from_str(r#"{"intValue":"7"}"#).expect("int");
        assert_eq!(
            attribute_value(&value, 0).expect("value"),
            AttributeValue::Int(7)
        );
        let value: AnyValue =
            serde_json::from_str(r#"{"arrayValue":{"values":[{"boolValue":true}]}}"#)
                .expect("array");
        assert_eq!(
            attribute_value(&value, 0).expect("value"),
            AttributeValue::Array(vec![AttributeValue::Bool(true)])
        );
        let value: AnyValue = serde_json::from_str(
            r#"{"kvlistValue":{"values":[{"key":"k","value":{"doubleValue":1.5}}]}}"#,
        )
        .expect("kvlist");
        assert_eq!(
            attribute_value(&value, 0).expect("value"),
            AttributeValue::KvList(vec![("k".to_string(), AttributeValue::Double(1.5))])
        );
    }

    #[test]
    fn redacts_sensitive_keys_and_bounds_attributes() {
        let values: Vec<KeyValue> = serde_json::from_str(
            r#"[{"key":"http.route","value":{"stringValue":"/users"}},
                {"key":"authorization","value":{"stringValue":"Bearer abc"}}]"#,
        )
        .expect("attributes");
        let map = attributes(&values).expect("bounded");
        assert_eq!(
            map.get("http.route"),
            Some(&AttributeValue::Str("/users".into()))
        );
        assert_eq!(
            map.get("authorization"),
            Some(&AttributeValue::Str("[redacted]".into()))
        );

        let mut too_deep = AnyValue::default();
        for _ in 0..MAX_ATTRIBUTE_DEPTH + 2 {
            too_deep = AnyValue {
                array_value: Some(ArrayValue {
                    values: vec![too_deep],
                }),
                ..AnyValue::default()
            };
        }
        assert!(attribute_value(&too_deep, 0).is_err(), "depth is bounded");
    }

    #[test]
    fn excluded_keys_are_dropped() {
        let values: Vec<KeyValue> = serde_json::from_str(
            r#"[{"key":"http.route","value":{"stringValue":"/users"}},
                {"key":"db.statement","value":{"stringValue":"SELECT 1"}}]"#,
        )
        .expect("attributes");
        let map = attributes_with_policy(&values, &["DB.STATEMENT".to_string()]).expect("bounded");
        assert!(map.contains_key("http.route"));
        assert!(!map.contains_key("db.statement"));
    }

    #[test]
    fn rejects_oversized_payloads() {
        let text = " ".repeat(MAX_PAYLOAD_BYTES as usize + 1);
        assert!(matches!(
            parse_request(&text),
            Err(RuntimeError::Limit { .. })
        ));
    }
}
