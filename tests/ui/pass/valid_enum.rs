use serde::{Deserialize, Serialize};
use serde_ordinal_derive::{DeserializeOrdinal, SerializeOrdinal};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Struct {
    vec: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, SerializeOrdinal, DeserializeOrdinal)]
enum ValidEnum {
    Variant1 { id: u64, field: Vec<(u64, Struct)> },
    Variant2(String),
    Variant3,
}

fn main() {}
