//! Two containers that hold byte lists of capacities 4 and 5 in one field have incompatible Merkleization.
use ssz_types::typenum::{U4, U5};
use ssz_types::VariableList;
use tree_hash_derive::TreeHash;

#[derive(TreeHash)]
struct Short {
    payload: VariableList<u8, U4>,
}

#[derive(TreeHash)]
struct Long {
    payload: VariableList<u8, U5>,
}

#[derive(TreeHash)]
#[tree_hash(enum_behaviour = "compatible_union")]
enum Payload {
    #[tree_hash(selector = "1")]
    Short(Short),
    #[tree_hash(selector = "2")]
    Long(Long),
}

fn main() {}
