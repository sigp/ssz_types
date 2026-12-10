//! Formats `FixedVector<FixedVector<u64, M>, N>` and similar types using quotes.
//!
//! E.g., a vector containing `[0, 1]` and `[2, 3]` serializes as `[["0", "1"], ["2", "3"]]`.
//!
//! Quotes can be optional during decoding. If the length of the outer collection or of any inner
//! collection is invalid, deserialization fails.

use crate::serde_utils::quoted_u64_var_list;
use serde::{de::Error, Deserialize, Deserializer, Serialize, Serializer};
use ssz::TryFromIter;

/// An inner collection which is deserialized from quoted or unquoted integers.
#[derive(Deserialize)]
#[serde(transparent, bound = "T: TryFromIter<u64>")]
pub struct QuotedInnerOwned<T>(#[serde(with = "quoted_u64_var_list")] pub T);

/// A reference to an inner collection which is serialized as quoted integers.
pub struct QuotedInnerRef<'a, T>(pub &'a T);

impl<'a, T, I> Serialize for QuotedInnerRef<'a, T>
where
    &'a T: IntoIterator<IntoIter = I>,
    I: Iterator<Item = &'a u64> + ExactSizeIterator,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        quoted_u64_var_list::serialize(self.0, serializer)
    }
}

pub fn serialize<'a, C, T, S>(value: &'a C, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
    &'a C: IntoIterator<Item = &'a T>,
    T: 'a,
    QuotedInnerRef<'a, T>: Serialize,
{
    serializer.collect_seq(value.into_iter().map(QuotedInnerRef))
}

pub fn deserialize<'de, D, C, T>(deserializer: D) -> Result<C, D::Error>
where
    D: Deserializer<'de>,
    C: TryFromIter<T>,
    T: TryFromIter<u64>,
{
    let inner = Vec::<QuotedInnerOwned<T>>::deserialize(deserializer)?;
    C::try_from_iter(inner.into_iter().map(|inner| inner.0))
        .map_err(|e| D::Error::custom(format!("{e:?}")))
}

#[cfg(test)]
mod test {
    use crate::FixedVector;
    use serde_derive::{Deserialize, Serialize};
    use typenum::{U2, U3};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Obj {
        #[serde(with = "crate::serde_utils::quoted_u64_vec_of_fixed_vec")]
        values: FixedVector<FixedVector<u64, U2>, U3>,
    }

    #[test]
    fn quoted_round_trip() {
        let json = r#"{"values":[["1","2"],["3","4"],["5","6"]]}"#;
        let obj: Obj = serde_json::from_str(json).unwrap();
        assert_eq!(obj.values[2][0], 5);
        assert_eq!(serde_json::to_string(&obj).unwrap(), json);
    }

    #[test]
    fn wrong_outer_length_err() {
        serde_json::from_str::<Obj>(r#"{ "values": [[1, 2], [3, 4]] }"#).unwrap_err();
        serde_json::from_str::<Obj>(r#"{ "values": [[1, 2], [3, 4], [5, 6], [7, 8]] }"#)
            .unwrap_err();
    }
}
