# serialize_ordinal_derive

A procedural macro for serializing Rust enums by their ordinal (position), producing compact tuple-based output.

## Overview

`SerializeOrdinal` derives `serde::ser::Serialize` for enums, encoding each variant as a tuple where:
- The first element is the variant's **ordinal** (0-indexed position)
- Remaining elements are the variant's **fields**

This is useful for compact binary protocols, network messages, or any case where you want variant position instead of name-based serialization.

## Example

```rust
use serde::Serialize;
use serialize_ordinal_derive::SerializeOrdinal;

#[derive(SerializeOrdinal)]
enum Message {
    Init { user_id: u64 },
    Ping(u64, String),
    Pong,
}

let msg = Message::Init { user_id: 42 };
let json = serde_json::to_string(&msg)?;
assert_eq!(json, "[0,42]");  // ordinal 0 + user_id 42

let msg = Message::Ping(99, "hello".into());
let json = serde_json::to_string(&msg)?;
assert_eq!(json, "[1,99,\"hello\"]");  // ordinal 1 + fields

let msg = Message::Pong;
let json = serde_json::to_string(&msg)?;
assert_eq!(json, "[2]");  // ordinal 2 only
```

## Features

- Works with named structs, tuple variants, and unit variants
- Preserves field order
- Compact serialization (no variant names)
- Works with any `serde` serializer (JSON, bincode, etc.)

## Limitations

- Only works on enums (not structs or unions)
- Supports at most **256 variants** (ordinal is `u8`)

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
serialize_ordinal_derive = "0.1"
serde = { version = "1.0", features = ["derive"] }
```

## License

Licensed under the MIT License. See `LICENSE` for details.

*Developed with assistance from large language models.*
