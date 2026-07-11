use serde_ordinal_derive::{DeserializeOrdinal, SerializeOrdinal};

#[derive(SerializeOrdinal, DeserializeOrdinal)]
enum Empty {}

fn main() {}
