use crate::tree_hash::vec_tree_hash_root;
use crate::Error;
use serde::Deserialize;
use serde_derive::Serialize;
use std::any::TypeId;
use std::marker::PhantomData;
use std::mem;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::slice::SliceIndex;
use tree_hash::{Hash256, MerkleShape};
use typenum::Unsigned;

pub use typenum;

/// Emulates a SSZ `Vector` (distinct from a Rust `Vec`).
///
/// An ordered, heap-allocated, fixed-length, homogeneous collection of `T`, with `N` values.
///
/// This struct is backed by a Rust `Vec` but constrained such that it must be instantiated with a
/// fixed number of elements and you may not add or remove elements, only modify.
///
/// The length of this struct is fixed at the type-level using
/// [typenum](https://crates.io/crates/typenum).
///
/// ## Note
///
/// Whilst it is possible with this library, SSZ declares that a `FixedVector` with a length of `0`
/// is illegal.
///
/// ## Example
///
/// ```
/// use ssz_types::{Error, FixedVector, typenum};
///
/// let base: Vec<u64> = vec![1, 2, 3, 4];
///
/// // Create a `FixedVector` from a `Vec` that has the expected length.
/// let exact: FixedVector<_, typenum::U4> = FixedVector::try_from(base.clone()).unwrap();
/// assert_eq!(&exact[..], &[1, 2, 3, 4]);
///
/// // Create a `FixedVector` from a `Vec` that is too long and you'll get an error.
/// let err = FixedVector::<_, typenum::U3>::try_from(base.clone()).unwrap_err();
/// assert_eq!(err, Error::OutOfBounds { i: 4, len: 3 });
///
/// // Create a `FixedVector` from a `Vec` that is too short and you'll get an error.
/// let err = FixedVector::<_, typenum::U5>::try_from(base.clone()).unwrap_err();
/// assert_eq!(err, Error::OutOfBounds { i: 4, len: 5 });
/// ```
#[derive(Clone, Serialize)]
#[serde(transparent)]
pub struct FixedVector<T, N> {
    vec: Vec<T>,
    _phantom: PhantomData<N>,
}

// Implement comparison functions even if N doesn't implement PartialEq
impl<T: PartialEq, N> PartialEq for FixedVector<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.vec == other.vec
    }
}
impl<T: Eq, N> Eq for FixedVector<T, N> {}
impl<T: std::hash::Hash, N> std::hash::Hash for FixedVector<T, N> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.vec.hash(state);
    }
}

impl<T: std::fmt::Debug, N> std::fmt::Debug for FixedVector<T, N> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.vec.fmt(f)
    }
}

impl<T, N: Unsigned> FixedVector<T, N> {
    /// Returns `Ok` if the given `vec` equals the fixed length of `Self`. Otherwise returns
    /// `Err`.
    pub fn new(vec: Vec<T>) -> Result<Self, Error> {
        if vec.len() == Self::capacity() {
            Ok(Self {
                vec,
                _phantom: PhantomData,
            })
        } else {
            Err(Error::OutOfBounds {
                i: vec.len(),
                len: Self::capacity(),
            })
        }
    }

    /// Create a new vector filled with clones of `elem`.
    pub fn from_elem(elem: T) -> Self
    where
        T: Clone,
    {
        Self {
            vec: vec![elem; N::to_usize()],
            _phantom: PhantomData,
        }
    }

    /// Identical to `self.capacity`, returns the type-level constant length.
    ///
    /// Exists for compatibility with `Vec`.
    pub fn len(&self) -> usize {
        self.vec.len()
    }

    /// True if the type-level constant length of `self` is zero.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the type-level constant length.
    pub fn capacity() -> usize {
        N::to_usize()
    }
}

impl<T, N: Unsigned> TryFrom<Vec<T>> for FixedVector<T, N> {
    type Error = Error;

    fn try_from(vec: Vec<T>) -> Result<Self, Error> {
        Self::new(vec)
    }
}

impl<T, N: Unsigned> From<FixedVector<T, N>> for Vec<T> {
    fn from(vector: FixedVector<T, N>) -> Vec<T> {
        vector.vec
    }
}

impl<T: Default, N: Unsigned> Default for FixedVector<T, N> {
    fn default() -> Self {
        Self {
            vec: (0..N::to_usize()).map(|_| T::default()).collect(),
            _phantom: PhantomData,
        }
    }
}

impl<T, N: Unsigned, I: SliceIndex<[T]>> Index<I> for FixedVector<T, N> {
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        Index::index(&self.vec, index)
    }
}

impl<T, N: Unsigned, I: SliceIndex<[T]>> IndexMut<I> for FixedVector<T, N> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        IndexMut::index_mut(&mut self.vec, index)
    }
}

impl<T, N: Unsigned> Deref for FixedVector<T, N> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.vec[..]
    }
}

// This implementation is required to use `get_mut` to access elements.
//
// It's safe because none of the methods on mutable slices allow changing the length
// of the backing vec.
impl<T, N: Unsigned> DerefMut for FixedVector<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.vec[..]
    }
}

impl<'a, T, N: Unsigned> IntoIterator for &'a FixedVector<T, N> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T, N: Unsigned> IntoIterator for FixedVector<T, N> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.vec.into_iter()
    }
}

impl<T, N: Unsigned> tree_hash::TreeHash for FixedVector<T, N>
where
    T: tree_hash::TreeHash,
{
    // The root pads the elements to the length `N` and mixes in nothing, as SSZ does for `Vector[type, N]`.
    //
    // SSZ forbids `Vector[type, 0]`, so an empty vector has no shape and keeps the opaque one.
    const MERKLE_SHAPE: &'static MerkleShape = if N::USIZE == 0 {
        &MerkleShape::opaque()
    } else {
        &MerkleShape::vector(T::MERKLE_SHAPE, N::USIZE)
    };

    fn tree_hash_type() -> tree_hash::TreeHashType {
        tree_hash::TreeHashType::Vector
    }

    fn tree_hash_packed_encoding(&self) -> tree_hash::PackedEncoding {
        unreachable!("Vector should never be packed.")
    }

    fn tree_hash_packing_factor() -> usize {
        unreachable!("Vector should never be packed.")
    }

    fn tree_hash_root(&self) -> Hash256 {
        vec_tree_hash_root::<T>(&self.vec, N::to_usize())
    }
}

impl<T, N: Unsigned> ssz::Encode for FixedVector<T, N>
where
    T: ssz::Encode,
{
    fn is_ssz_fixed_len() -> bool {
        T::is_ssz_fixed_len()
    }

    fn ssz_fixed_len() -> usize {
        if <Self as ssz::Encode>::is_ssz_fixed_len() {
            T::ssz_fixed_len() * N::to_usize()
        } else {
            ssz::BYTES_PER_LENGTH_OFFSET
        }
    }

    fn ssz_bytes_len(&self) -> usize {
        self.vec.ssz_bytes_len()
    }

    fn ssz_append(&self, buf: &mut Vec<u8>) {
        if T::is_ssz_fixed_len() {
            buf.reserve(T::ssz_fixed_len() * self.len());

            for item in &self.vec {
                item.ssz_append(buf);
            }
        } else {
            let mut encoder =
                ssz::SszEncoder::container(buf, self.len() * ssz::BYTES_PER_LENGTH_OFFSET);

            for item in &self.vec {
                encoder.append(item);
            }

            encoder.finalize();
        }
    }
}

impl<T, N: Unsigned> ssz::TryFromIter<T> for FixedVector<T, N> {
    type Error = Error;

    fn try_from_iter<I>(value: I) -> Result<Self, Self::Error>
    where
        I: IntoIterator<Item = T>,
    {
        let n = N::to_usize();
        let iter = value.into_iter();

        let (_, opt_max_len) = iter.size_hint();
        let mut vec =
            Vec::with_capacity(opt_max_len.map_or(n, |max_len| std::cmp::min(n, max_len)));

        for item in iter {
            // Bail out as soon as the length tries to exceed the limit. This guards against
            // memory denial-of-service attacks.
            if vec.len() >= n {
                return Err(Error::OutOfBounds {
                    i: vec.len(),
                    len: n,
                });
            }
            vec.push(item);
        }
        Self::new(vec)
    }
}

impl<T, N: Unsigned> ssz::Decode for FixedVector<T, N>
where
    T: ssz::Decode + 'static,
{
    fn is_ssz_fixed_len() -> bool {
        T::is_ssz_fixed_len()
    }

    fn ssz_fixed_len() -> usize {
        if <Self as ssz::Decode>::is_ssz_fixed_len() {
            T::ssz_fixed_len() * N::to_usize()
        } else {
            ssz::BYTES_PER_LENGTH_OFFSET
        }
    }

    fn from_ssz_bytes(bytes: &[u8]) -> Result<Self, ssz::DecodeError> {
        let fixed_len = N::to_usize();

        if bytes.is_empty() {
            Err(ssz::DecodeError::InvalidByteLength {
                len: 0,
                expected: 1,
            })
        } else if TypeId::of::<T>() == TypeId::of::<u8>() {
            if bytes.len() != fixed_len {
                return Err(ssz::DecodeError::BytesInvalid(format!(
                    "FixedVector of {} items has {} items",
                    fixed_len,
                    bytes.len(),
                )));
            }

            // Safety: We've verified T is u8, so Vec<T> *is* Vec<u8>.
            let vec_u8 = bytes.to_vec();
            let vec_t = unsafe { mem::transmute::<Vec<u8>, Vec<T>>(vec_u8) };
            Self::new(vec_t).map_err(|e| {
                ssz::DecodeError::BytesInvalid(format!(
                    "Wrong number of FixedVector elements: {:?}",
                    e
                ))
            })
        } else if T::is_ssz_fixed_len() {
            let num_items = bytes
                .len()
                .checked_div(T::ssz_fixed_len())
                .ok_or(ssz::DecodeError::ZeroLengthItem)?;

            if num_items != fixed_len {
                return Err(ssz::DecodeError::BytesInvalid(format!(
                    "FixedVector of {} items has {} items",
                    fixed_len, num_items
                )));
            }

            // Check that we have a whole number of items and that it is safe to use chunks_exact
            if !bytes.len().is_multiple_of(T::ssz_fixed_len()) {
                return Err(ssz::DecodeError::BytesInvalid(format!(
                    "FixedVector of {} items has {} bytes",
                    num_items,
                    bytes.len()
                )));
            }

            let mut vec = Vec::with_capacity(num_items);
            for chunk in bytes.chunks_exact(T::ssz_fixed_len()) {
                vec.push(T::from_ssz_bytes(chunk)?);
            }

            Self::new(vec).map_err(|e| {
                ssz::DecodeError::BytesInvalid(format!(
                    "Wrong number of FixedVector elements: {:?}",
                    e
                ))
            })
        } else {
            let vec = ssz::decode_list_of_variable_length_items(bytes, Some(fixed_len))?;
            Self::new(vec).map_err(|e| {
                ssz::DecodeError::BytesInvalid(format!(
                    "Wrong number of FixedVector elements: {:?}",
                    e
                ))
            })
        }
    }
}

impl<'de, T, N> Deserialize<'de> for FixedVector<T, N>
where
    T: Deserialize<'de>,
    N: Unsigned,
{
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let vec = Vec::<T>::deserialize(deserializer)?;
        if vec.len() == N::to_usize() {
            Ok(FixedVector {
                vec,
                _phantom: PhantomData,
            })
        } else {
            Err(serde::de::Error::custom(format!(
                "Wrong number of FixedVector elements. Expected {}, actual {}",
                N::to_usize(),
                vec.len(),
            )))
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a, T: arbitrary::Arbitrary<'a>, N: 'static + Unsigned> arbitrary::Arbitrary<'a>
    for FixedVector<T, N>
{
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let size = N::to_usize();
        let mut vec: Vec<T> = Vec::with_capacity(size);
        for _ in 0..size {
            vec.push(<T>::arbitrary(u)?);
        }
        Self::new(vec).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::VariableList;
    use ssz::*;
    use std::collections::HashSet;
    use tree_hash::{merkle_root, FieldShape, MerkleShape, TreeHash};
    use tree_hash_derive::TreeHash;
    use typenum::*;

    #[test]
    fn new() {
        let vec = vec![42; 5];
        let fixed: Result<FixedVector<u64, U4>, _> = FixedVector::new(vec);
        assert!(fixed.is_err());

        let vec = vec![42; 3];
        let fixed: Result<FixedVector<u64, U4>, _> = FixedVector::new(vec);
        assert!(fixed.is_err());

        let vec = vec![42; 4];
        let fixed: Result<FixedVector<u64, U4>, _> = FixedVector::new(vec);
        assert!(fixed.is_ok());
    }

    #[test]
    fn indexing() {
        let mut vec = vec![1, 2];
        vec.resize_with(8192, u64::default);

        let mut fixed: FixedVector<u64, U8192> = vec.clone().try_into().unwrap();

        assert_eq!(fixed[0], 1);
        assert_eq!(&fixed[0..1], &vec[0..1]);
        assert_eq!((fixed[..]).len(), 8192);

        fixed[1] = 3;
        assert_eq!(fixed[1], 3);
    }

    #[test]
    fn wrong_length() {
        // Too long.
        let vec = vec![42; 5];
        let err = FixedVector::<u64, U4>::try_from(vec.clone()).unwrap_err();
        assert_eq!(err, Error::OutOfBounds { i: 5, len: 4 });

        // Too short.
        let vec = vec![42; 3];
        let err = FixedVector::<u64, U4>::try_from(vec.clone()).unwrap_err();
        assert_eq!(err, Error::OutOfBounds { i: 3, len: 4 });

        // Too short (empty).
        let vec = vec![];
        let err = FixedVector::<u64, U4>::try_from(vec).unwrap_err();
        assert_eq!(err, Error::OutOfBounds { i: 0, len: 4 });
    }

    #[test]
    fn deref() {
        let vec = vec![0, 2, 4, 6];
        let fixed: FixedVector<u64, U4> = FixedVector::try_from(vec).unwrap();

        assert_eq!(fixed.first(), Some(&0));
        assert_eq!(fixed.get(3), Some(&6));
        assert_eq!(fixed.get(4), None);
    }

    #[test]
    fn iterator() {
        let vec = vec![0, 2, 4, 6];
        let fixed: FixedVector<u64, U4> = FixedVector::try_from(vec).unwrap();

        // test the reference version
        assert_eq!((&fixed).into_iter().sum::<u64>(), 12);
        // test the owned version
        assert_eq!(fixed.into_iter().sum::<u64>(), 12);
    }

    #[test]
    fn ssz_encode() {
        let vec: FixedVector<u16, U2> = vec![0; 2].try_into().unwrap();
        assert_eq!(vec.as_ssz_bytes(), vec![0, 0, 0, 0]);
        assert_eq!(<FixedVector<u16, U2> as Encode>::ssz_fixed_len(), 4);
    }

    fn ssz_round_trip<T: Encode + Decode + std::fmt::Debug + PartialEq>(item: T) {
        let encoded = &item.as_ssz_bytes();
        assert_eq!(item.ssz_bytes_len(), encoded.len());
        assert_eq!(T::from_ssz_bytes(encoded), Ok(item));
    }

    #[test]
    fn ssz_round_trip_u16_len_8() {
        ssz_round_trip::<FixedVector<u16, U8>>(vec![42; 8].try_into().unwrap());
        ssz_round_trip::<FixedVector<u16, U8>>(vec![0; 8].try_into().unwrap());
    }

    // Test byte decoding (we have a specialised code path with unsafe code that NEEDS coverage).
    #[test]
    fn ssz_round_trip_u8_len_1024() {
        ssz_round_trip::<FixedVector<u8, U1024>>(vec![42; 1024].try_into().unwrap());
        ssz_round_trip::<FixedVector<u8, U1024>>(vec![0; 1024].try_into().unwrap());
    }

    // bool is layout equivalent to u8 but must not use the same unsafe codepath because not all u8
    // values are valid bools.
    #[test]
    fn ssz_round_trip_bool_len_1024() {
        assert_eq!(mem::size_of::<bool>(), 1);
        assert_eq!(mem::align_of::<bool>(), 1);
        ssz_round_trip::<FixedVector<bool, U1024>>(vec![true; 1024].try_into().unwrap());
        ssz_round_trip::<FixedVector<bool, U1024>>(vec![false; 1024].try_into().unwrap());
    }

    // Decoding a u8 vector as a vector of bools must fail, if we aren't careful we could trigger UB.
    #[test]
    fn ssz_u8_to_bool_len_1024() {
        let list_u8 = FixedVector::<u8, U8>::new(vec![0, 1, 2, 3, 4, 5, 6, 7]).unwrap();
        FixedVector::<bool, U8>::from_ssz_bytes(&list_u8.as_ssz_bytes()).unwrap_err();
    }

    #[test]
    fn ssz_u8_len_1024_too_long() {
        assert_eq!(
            FixedVector::<u8, U1024>::from_ssz_bytes(&vec![42; 1025]).unwrap_err(),
            ssz::DecodeError::BytesInvalid("FixedVector of 1024 items has 1025 items".into())
        );
    }

    #[test]
    fn ssz_u64_len_1024_too_long() {
        assert_eq!(
            FixedVector::<u64, U1024>::from_ssz_bytes(&vec![42; 8 * 1025]).unwrap_err(),
            ssz::DecodeError::BytesInvalid("FixedVector of 1024 items has 1025 items".into())
        );
    }

    // Decoding an input with invalid trailing bytes MUST fail.
    #[test]
    fn ssz_bytes_u32_trailing() {
        let bytes = [1, 0, 0, 0, 2, 0, 0, 0, 1];
        assert_eq!(
            FixedVector::<u32, U2>::from_ssz_bytes(&bytes).unwrap_err(),
            ssz::DecodeError::BytesInvalid("FixedVector of 2 items has 9 bytes".into())
        );
    }

    #[test]
    fn tree_hash_u8() {
        let fixed: FixedVector<u8, U0> = FixedVector::try_from(vec![]).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&[0; 8], 0));

        let fixed: FixedVector<u8, U1> = FixedVector::try_from(vec![0; 1]).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&[0; 8], 0));

        let fixed: FixedVector<u8, U8> = FixedVector::try_from(vec![0; 8]).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&[0; 8], 0));

        let fixed: FixedVector<u8, U16> = FixedVector::try_from(vec![42; 16]).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&[42; 16], 0));

        let source: Vec<u8> = (0..16).collect();
        let fixed: FixedVector<u8, U16> = FixedVector::try_from(source.clone()).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&source, 0));
    }

    #[derive(Clone, Copy, TreeHash, Default)]
    struct A {
        a: u32,
        b: u32,
    }

    fn repeat(input: &[u8], n: usize) -> Vec<u8> {
        let mut output = vec![];

        for _ in 0..n {
            output.append(&mut input.to_vec());
        }

        output
    }

    #[test]
    fn tree_hash_composite() {
        let a = A { a: 0, b: 1 };

        let fixed: FixedVector<A, U0> = FixedVector::try_from(vec![]).unwrap();
        assert_eq!(fixed.tree_hash_root(), merkle_root(&[0; 32], 0));

        let fixed: FixedVector<A, U1> = FixedVector::try_from(vec![a]).unwrap();
        assert_eq!(
            fixed.tree_hash_root(),
            merkle_root(a.tree_hash_root().as_slice(), 0)
        );

        let fixed: FixedVector<A, U8> = FixedVector::try_from(vec![a; 8]).unwrap();
        assert_eq!(
            fixed.tree_hash_root(),
            merkle_root(&repeat(a.tree_hash_root().as_slice(), 8), 0)
        );

        let fixed: FixedVector<A, U13> = FixedVector::try_from(vec![a; 13]).unwrap();
        assert_eq!(
            fixed.tree_hash_root(),
            merkle_root(&repeat(a.tree_hash_root().as_slice(), 13), 0)
        );

        let fixed: FixedVector<A, U16> = FixedVector::try_from(vec![a; 16]).unwrap();
        assert_eq!(
            fixed.tree_hash_root(),
            merkle_root(&repeat(a.tree_hash_root().as_slice(), 16), 0)
        );
    }

    #[test]
    fn std_hash() {
        let x: FixedVector<u32, U16> = FixedVector::try_from(vec![3; 16]).unwrap();
        let y: FixedVector<u32, U16> = FixedVector::try_from(vec![4; 16]).unwrap();
        let mut hashset = HashSet::new();

        for value in [x.clone(), y.clone()] {
            assert!(hashset.insert(value.clone()));
            assert!(!hashset.insert(value.clone()));
            assert!(hashset.contains(&value));
        }
        assert_eq!(hashset.len(), 2);
    }
    #[test]
    fn serde_invalid_length() {
        use typenum::U4;
        let json = serde_json::json!([1, 2, 3, 4, 5]);
        let result: Result<FixedVector<u64, U4>, _> = serde_json::from_value(json);
        assert!(result.is_err());

        let json = serde_json::json!([1, 2, 3]);
        let result: Result<FixedVector<u64, U4>, _> = serde_json::from_value(json);
        assert!(result.is_err());

        let json = serde_json::json!([1, 2, 3, 4]);
        let result: Result<FixedVector<u64, U4>, _> = serde_json::from_value(json);
        assert!(result.is_ok());
    }

    #[test]
    fn debug_transparent() {
        let vec: FixedVector<u64, U4> = FixedVector::try_from(vec![1, 2, 3, 4]).unwrap();
        let debug_output = format!("{:?}", vec);

        assert_eq!(debug_output, "[1, 2, 3, 4]");
    }

    #[test]
    fn merkle_shape_is_a_vector_of_the_element_shape_and_length() {
        // Oracle: SSZ merkleizes `Vector[type, N]` over the chunks of its `N` elements, with no length mixed in.
        // The root above pads to `N` elements and mixes in nothing, so the shape is that vector.
        const UINT8: MerkleShape = MerkleShape::uint(8);
        const UINT32: MerkleShape = MerkleShape::uint(32);
        const UINT64: MerkleShape = MerkleShape::uint(64);
        const LIST: MerkleShape = MerkleShape::list(&UINT8, 2);
        const CONTAINER: MerkleShape =
            MerkleShape::container(&[FieldShape::new("a", &UINT32), FieldShape::new("b", &UINT32)]);

        // Basic elements: four `uint64`, and one byte, the shortest legal vector.
        assert_eq!(
            *FixedVector::<u64, U4>::MERKLE_SHAPE,
            MerkleShape::vector(&UINT64, 4)
        );
        assert_eq!(
            *FixedVector::<u8, U1>::MERKLE_SHAPE,
            MerkleShape::vector(&UINT8, 1)
        );

        // Composite elements: a vector of lists, and a vector of containers with fields `a` and `b`.
        assert_eq!(
            *FixedVector::<VariableList<u8, U2>, U3>::MERKLE_SHAPE,
            MerkleShape::vector(&LIST, 3)
        );
        assert_eq!(
            *FixedVector::<A, U8>::MERKLE_SHAPE,
            MerkleShape::vector(&CONTAINER, 8)
        );
    }

    #[test]
    fn merkle_shape_of_an_empty_vector_is_opaque() {
        // SSZ forbids `Vector[type, 0]`, so an empty vector declares no shape, as an empty byte array does.
        assert_eq!(*FixedVector::<u64, U0>::MERKLE_SHAPE, MerkleShape::opaque());
        assert_eq!(
            *FixedVector::<u8, U0>::MERKLE_SHAPE,
            *<[u8; 0]>::MERKLE_SHAPE
        );
    }
}
