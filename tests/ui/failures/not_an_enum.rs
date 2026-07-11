use serde_ordinal_derive::{DeserializeOrdinal, SerializeOrdinal};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, SerializeOrdinal, DeserializeOrdinal)]
struct Struct {
    vec: Vec<u64>,
}

fn main() {}
