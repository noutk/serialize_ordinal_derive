# serde-ordinal-derive

[![CI](https://github.com/noutk/serde-ordinal-derive/actions/workflows/rust.yml/badge.svg)](https://github.com/noutk/serde-ordinal-derive/actions)
[![Coverage](https://img.shields.io/badge/coverage-95.76%25-brightgreen)]()
[![Crates.io](https://img.shields.io/crates/v/serde-ordinal-derive.svg)](https://crates.io/crates/serde-ordinal-derive)
[![Downloads](https://img.shields.io/crates/d/serde-ordinal-derive.svg)](https://crates.io/crates/serde-ordinal-derive)
[![Docs.rs](https://docs.rs/serde-ordinal-derive/badge.svg)](https://docs.rs/serde-ordinal-derive)
[![License](https://img.shields.io/crates/l/serde-ordinal-derive.svg)](LICENSE)

Procedural macros for serializing and deserializing Rust enums by their ordinal (declaration order), producing compact tuple-based output.

## Overview

These macros derive `serde::Serialize` and `serde::Deserialize` for enums, encoding each variant as a tuple where:
- The first element is the variant's **ordinal** (0-indexed position)
- The remaining elements are the variant's **fields**

This is useful for compact binary protocols, network messages, or any case where you want variant's ordinal instead of name-based serialization.

## Example

```rust
use serde_ordinal_derive::{DeserializeOrdinal, SerializeOrdinal};

#[derive(Debug, PartialEq, SerializeOrdinal, DeserializeOrdinal)]
enum Message {
    Init { id: u64 },
    Ping(u64, String),
    Pong,
}

fn main() {
    // Serialization
    let msg = Message::Init { id: 42 };
    let json = serde_json::to_string(&msg).unwrap();
    assert_eq!(json, "[0,42]");  // ordinal 0 + id 42

    let msg = Message::Ping(99, "hello".into());
    let json = serde_json::to_string(&msg).unwrap();
    assert_eq!(json, "[1,99,\"hello\"]");  // ordinal 1 + fields

    let msg = Message::Pong;
    let json = serde_json::to_string(&msg).unwrap();
    assert_eq!(json, "[2]");  // ordinal 2 only

    // Deserialization
    let msg: Message = serde_json::from_str("[0,42]").unwrap();
    assert_eq!(msg, Message::Init { id: 42 });
}
```

## Features

- **SerializeOrdinal**: Derives `Serialize` for compact enum encoding
- **DeserializeOrdinal**: Derives `Deserialize` to reconstruct enums from tuples
- Supports named struct variants, tuple variants, and unit variants
- Preserves field order during (de)serialization
- Works with any `serde` serializer/deserializer (JSON, bincode, etc.)

## Supported Variant Types

- Struct variants with named fields: `Variant { field: Type }`
- Tuple variants with unnamed fields: `Variant(Type, Type)`
- Unit variants: `Variant`

## Limitations

- Only works on enums (not structs or unions)
- Supports at most **256 variants** (ordinal is `u8`)
- Compile-time error if the enum has more than 256 variants

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
serde = { version = "1", features = ["derive"] }
serde-ordinal-derive = "0.1"

# Some serde data format:
serde_json = "1"
rmp-serde  = "1"
```

## License

Licensed under the MIT License. See `LICENSE` for details.

*Developed with assistance from large language models.*
