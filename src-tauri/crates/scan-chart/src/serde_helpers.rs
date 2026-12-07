//! Serde adapters that make serialized output match `JSON.stringify`.

/// Serializes an `f64` the way `JSON.stringify` writes a JS number: integral values as integers
/// (so `-0` becomes `0`), other finite values as floats, and `NaN`/`±Infinity` as `null`.
/// Deserializes `null` back to `NaN`.
pub mod js_number {
    use serde::{Deserialize, Deserializer, Serializer};

    const MAX_SAFE: f64 = 9_007_199_254_740_992.0;

    pub fn serialize<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
        let value = *value;
        if !value.is_finite() {
            serializer.serialize_none()
        } else if value.trunc() == value && value.abs() <= MAX_SAFE {
            serializer.serialize_i64(value as i64)
        } else {
            serializer.serialize_f64(value)
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(deserializer)?.unwrap_or(f64::NAN))
    }

    /// For `Option<f64>` fields that are omitted when `None` (JS `undefined`).
    pub mod option {
        use serde::{Deserialize, Deserializer, Serializer};

        pub fn serialize<S: Serializer>(
            value: &Option<f64>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(value) => super::serialize(value, serializer),
                None => serializer.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<f64>, D::Error> {
            // A present `null` was a non-finite number
            Ok(Some(
                Option::<f64>::deserialize(deserializer)?.unwrap_or(f64::NAN),
            ))
        }
    }
}

/// Serializes bytes the way `JSON.stringify` writes a `Uint8Array`: `{"0":b0,"1":b1,...}`.
pub mod js_uint8array {
    use std::fmt;

    use serde::de::{MapAccess, SeqAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(value.len()))?;
        for (index, byte) in value.iter().enumerate() {
            map.serialize_entry(&index.to_string(), byte)?;
        }
        map.end()
    }

    struct BytesVisitor;

    impl<'de> Visitor<'de> for BytesVisitor {
        type Value = Vec<u8>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a Uint8Array serialized as an index-keyed object, or a byte array")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut entries: Vec<(usize, u8)> = Vec::new();
            while let Some((key, value)) = map.next_entry::<String, u8>()? {
                let index = key.parse::<usize>().map_err(serde::de::Error::custom)?;
                entries.push((index, value));
            }
            entries.sort_by_key(|(index, _)| *index);
            Ok(entries.into_iter().map(|(_, value)| value).collect())
        }

        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut bytes = Vec::new();
            while let Some(byte) = seq.next_element::<u8>()? {
                bytes.push(byte);
            }
            Ok(bytes)
        }

        fn visit_bytes<E: serde::de::Error>(self, v: &[u8]) -> Result<Self::Value, E> {
            Ok(v.to_vec())
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        deserializer.deserialize_any(BytesVisitor)
    }

    /// For `Option<Vec<u8>>` fields that are `null` when `None`.
    pub mod option {
        use std::fmt;

        use serde::de::Visitor;
        use serde::{Deserializer, Serializer};

        pub fn serialize<S: Serializer>(
            value: &Option<Vec<u8>>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match value {
                Some(value) => super::serialize(value, serializer),
                None => serializer.serialize_none(),
            }
        }

        struct OptionVisitor;

        impl<'de> Visitor<'de> for OptionVisitor {
            type Value = Option<Vec<u8>>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("null or a Uint8Array")
            }

            fn visit_none<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(None)
            }

            fn visit_unit<E: serde::de::Error>(self) -> Result<Self::Value, E> {
                Ok(None)
            }

            fn visit_some<D: Deserializer<'de>>(
                self,
                deserializer: D,
            ) -> Result<Self::Value, D::Error> {
                super::deserialize(deserializer).map(Some)
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Vec<u8>>, D::Error> {
            deserializer.deserialize_option(OptionVisitor)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::interfaces::Difficulty;
    use crate::interfaces::{
        AlbumArt, ChartIssue, ChartIssueType, DrumType, Instrument, TrackHashEntry,
    };

    #[test]
    fn serializes_like_json_stringify() {
        let art = AlbumArt {
            data: vec![255, 216],
            md5: "x".to_string(),
        };
        assert_eq!(
            serde_json::to_string(&art).expect("serializes"),
            r#"{"data":{"0":255,"1":216},"md5":"x"}"#
        );

        let hash = TrackHashEntry {
            instrument: Instrument::GuitarCoopGhl,
            difficulty: Difficulty::Expert,
            hash: "h".into(),
            bchart: None,
        };
        assert_eq!(
            serde_json::to_string(&hash).expect("serializes"),
            r#"{"instrument":"guitarcoopghl","difficulty":"expert","hash":"h","bchart":null}"#
        );

        let issue = ChartIssue {
            instrument: None,
            difficulty: None,
            note_issue: ChartIssueType::IsDefaultBpm,
            description: "d".into(),
        };
        assert_eq!(
            serde_json::to_string(&issue).expect("serializes"),
            r#"{"instrument":null,"difficulty":null,"noteIssue":"isDefaultBPM","description":"d"}"#
        );
        assert_eq!(
            serde_json::to_string(&Some(DrumType::FiveLane)).expect("serializes"),
            "2"
        );
    }

    #[test]
    fn js_numbers() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct N(#[serde(with = "super::js_number")] f64);
        assert_eq!(serde_json::to_string(&N(5.0)).expect("serializes"), "5");
        assert_eq!(serde_json::to_string(&N(-0.0)).expect("serializes"), "0");
        assert_eq!(serde_json::to_string(&N(1.5)).expect("serializes"), "1.5");
        assert_eq!(
            serde_json::to_string(&N(f64::INFINITY)).expect("serializes"),
            "null"
        );
        assert!(
            serde_json::from_str::<N>("null")
                .expect("deserializes")
                .0
                .is_nan()
        );

        let art: AlbumArt =
            serde_json::from_str(r#"{"data":{"1":2,"0":1},"md5":"m"}"#).expect("deserializes");
        assert_eq!(art.data, vec![1, 2]);
    }
}
