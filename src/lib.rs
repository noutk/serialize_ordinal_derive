//! Two procedural macros for serializing and deserializing enums by their ordinal (position).
//!
//! These macros derive [`serde::ser::Serialize`] and [`serde::de::Deserialize`] for enums,
//! encoding each variant as a tuple with the variant's ordinal as the first element.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Data, DataEnum, DeriveInput, Fields, Ident, parse_macro_input};

/// Derives [`serde::ser::Serialize`] for enums, serializing each variant as a tuple
/// where the first element is the variant's ordinal (0-indexed position) and
/// remaining elements are the variant's fields.
///
/// # Example
///
/// ```
/// #[derive(serde_ordinal_derive::SerializeOrdinal)]
/// enum Message {
///     Init { id: u64 },
///     Ping(u64),
///     Pong,
/// }
///
/// let msg = Message::Init { id: 42 };
/// let json = serde_json::to_string(&msg).unwrap();
/// assert_eq!(json, r#"[0,42]"#);
/// ```
///
/// # Supported Variant Types
///
/// - Struct variants with named fields: `Variant { field: Type }`
/// - Tuple variants with unnamed fields: `Variant(Type, Type)`
/// - Unit variants: `Variant`
///
/// # Limitations
///
/// - Only works on enums (not structs or unions)
/// - Supports at most 256 variants (ordinal is [`u8`])
/// - Compile-time error if the enum has more than 256 variants
#[proc_macro_derive(SerializeOrdinal)]
pub fn derive_serialize_ordinal(tokens: TokenStream) -> TokenStream {
    let input = parse_macro_input!(tokens as DeriveInput);

    // Get enum if valid
    let data_enum = match get_data_enum(&input) {
        Ok(data_enum) => data_enum,
        Err(err) => return err,
    };

    let enum_ident = &input.ident;

    // For each enum variant, build a match arm
    let match_arms: Vec<TokenStream2> = data_enum
        .variants
        .iter()
        .enumerate()
        .map(|(index, variant)| {
            let ordinal = index as u8; // Safe cast due to earlier check
            build_serialize_match_arm(ordinal, enum_ident, &variant.ident, &variant.fields)
        })
        .collect();

    // Generate full match expression
    let match_expr = if match_arms.is_empty() {
        quote! { unreachable!() }
    } else {
        quote! {
            match self {
                #(#match_arms)*
            }
        }
    };

    // Implement `Serialize` for the given enum
    let expanded = quote! {
        impl serde::Serialize for #enum_ident {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where S: serde::ser::Serializer {
                use serde::ser::{Serializer, SerializeTuple};

                #match_expr
            }
        }
    };

    expanded.into()
}

/// Derives [`serde::de::Deserialize`] for enums, deserializing from tuples
/// where the first element is the variant's ordinal and remaining elements
/// are the variant's fields.
///
/// # Example
///
/// ```
/// #[derive(Debug, PartialEq, serde_ordinal_derive::DeserializeOrdinal)]
/// enum Message {
///     Init { id: u64 },
///     Ping(u64),
///     Pong,
/// }
///
/// let json = r#"[0,42]"#;
/// let msg: Message = serde_json::from_str(json).unwrap();
/// assert_eq!(msg, Message::Init { id: 42 });
/// ```
///
/// # Supported Variant Types
///
/// - Struct variants with named fields: `Variant { field: Type }`
/// - Tuple variants with unnamed fields: `Variant(Type, Type)`
/// - Unit variants: `Variant`
///
/// # Limitations
///
/// - Only works on enums (not structs or unions)
/// - Supports at most 256 variants (ordinal is [`u8`])
/// - Compile-time error if the enum has more than 256 variants
///
/// # Errors
///
/// Returns a deserialization error if:
/// - The input is not a sequence
/// - The ordinal is not a valid `u8`
/// - The ordinal does not correspond to any variant
#[proc_macro_derive(DeserializeOrdinal)]
pub fn derive_deserialize_ordinal(tokens: TokenStream) -> TokenStream {
    let input = parse_macro_input!(tokens as DeriveInput);

    // Get enum if valid
    let data_enum = match get_data_enum(&input) {
        Ok(data_enum) => data_enum,
        Err(err) => return err,
    };

    let enum_ident = &input.ident;
    let visitor_ident = format_ident!("{}Visitor", enum_ident);

    // Build match arms for each variant
    let match_arms: Vec<TokenStream2> = data_enum
        .variants
        .iter()
        .enumerate()
        .map(|(index, variant)| {
            let ordinal = index as u8;
            build_deserialize_match_arm(ordinal, enum_ident, &variant.ident, &variant.fields)
        })
        .collect();

    // Build ordinal variants string for error messages
    let ordinal_strs: Vec<String> = (0..data_enum.variants.len())
        .map(|i| i.to_string())
        .collect();

    // Implement `Deserialize` for the given enum
    let expanded = quote! {
        impl<'de> serde::Deserialize<'de> for #enum_ident {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where D: serde::Deserializer<'de> {
                use serde::de::{Error, SeqAccess, Visitor};
                use std::fmt;

                struct #visitor_ident;

                impl<'de> Visitor<'de> for #visitor_ident {
                    type Value = #enum_ident;

                    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                        formatter.write_str("a tuple with ordinal and fields")
                    }

                    fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
                    where A: SeqAccess<'de> {
                        // First element is the ordinal
                        let ordinal: u8 = seq
                            .next_element()?
                            .ok_or_else(|| Error::invalid_length(0, &self))?;

                        // Deserialize based on ordinal or throw error if out of bounds
                        match ordinal {
                            #(#match_arms)*
                            _ => Err(Error::unknown_variant(
                                &ordinal.to_string(),
                                &[#(#ordinal_strs),*],
                            )),
                        }
                    }
                }

                deserializer.deserialize_seq(#visitor_ident)
            }
        }
    };

    expanded.into()
}

/// Gets [`DataEnum`] if the input is an enum that has at most 256 variants.
fn get_data_enum(input: &DeriveInput) -> Result<&DataEnum, TokenStream> {
    match &input.data {
        Data::Enum(data_enum) if data_enum.variants.len() <= u8::MAX as usize + 1 => Ok(data_enum),
        _ => Err(syn::Error::new_spanned(
            &input,
            "serde-ordinal can only be derived for enums with at most 256 variants",
        )
        .to_compile_error()
        .into()),
    }
}

/// Generates a single match arm that serializes a variant as a tuple containing
/// its ordinal followed by its fields.
fn build_serialize_match_arm(
    ordinal: u8,
    enum_ident: &Ident,
    variant_ident: &Ident,
    variant_fields: &Fields,
) -> TokenStream2 {
    let (pattern, field_idents) = match variant_fields {
        // Struct: Extract field names and build `{ name1, name2 }` destructuring pattern
        Fields::Named(fields_named) => {
            let idents: Vec<Ident> = fields_named
                .named
                .iter()
                .map(|f| f.ident.clone().expect("named field must have ident"))
                .collect();
            let pattern = quote! { { #(#idents),* } };
            (pattern, idents)
        }
        // Tuple: Generate names and build `(_0, _1)` destructuring pattern
        Fields::Unnamed(fields_unnamed) => {
            let idents: Vec<Ident> = (0..fields_unnamed.unnamed.len())
                .map(|i| format_ident!("_{}", i))
                .collect();
            let pattern = quote! { (#(#idents),*) };
            (pattern, idents)
        }
        // Unit: No fields to destructure
        Fields::Unit => (quote! {}, vec![]),
    };

    // Create a list of the ordinal + the variant's fields
    let elements: Vec<TokenStream2> = std::iter::once(quote! { #ordinal })
        .chain(field_idents.iter().map(|f| quote! { #f }))
        .collect();

    let count = elements.len();
    quote! {
        // fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        // where S: serde::ser::Serializer {
        //     use serde::ser::{Serializer, SerializeTuple};
        //
        //     match self {...

        // Match arm for enum variant
        #enum_ident::#variant_ident #pattern => {
            let mut tup = Serializer::serialize_tuple(serializer, #count)?;
            // Serialize each element (ordinal + fields)
            #(SerializeTuple::serialize_element(&mut tup, &#elements)?;)*
            SerializeTuple::end(tup)
        }

        //     }
        // }
    }
}

/// Generates a single match arm that deserializes a variant from a sequence.
fn build_deserialize_match_arm(
    ordinal: u8,
    enum_ident: &Ident,
    variant_ident: &Ident,
    variant_fields: &Fields,
) -> TokenStream2 {
    let field_count = match variant_fields {
        Fields::Named(f) => f.named.len(),
        Fields::Unnamed(f) => f.unnamed.len(),
        Fields::Unit => 0,
    };

    // Deserialize all fields
    let field_deserializations: Vec<TokenStream2> = (0..field_count)
        .map(|i| {
            let field_index = i + 1;
            quote! {
                // use serde::de::{Error, SeqAccess};
                //
                // fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
                // where A: SeqAccess<'de> {
                //     let ordinal: u8;
                //     match ordinal {...,
                //         #ordinal => Ok(#enum_ident::#variant_ident(...,

                seq
                    .next_element()?
                    .ok_or_else(|| Error::invalid_length(#field_index, &self))?

                //         )),
                //         _ => Err(Error::unknown_variant(...)),
                //     }
                // }
            }
        })
        .collect();

    // Construct variant
    let variant_construction = match variant_fields {
        Fields::Named(fields_named) => {
            let field_names: Vec<_> = fields_named.named.iter().map(|f| &f.ident).collect();
            quote! {
                #enum_ident::#variant_ident { #(#field_names: #field_deserializations),* }
            }
        }
        Fields::Unnamed(_) => {
            quote! {
                #enum_ident::#variant_ident(#(#field_deserializations),*)
            }
        }
        Fields::Unit => {
            quote! {
                #enum_ident::#variant_ident
            }
        }
    };

    quote! {
        #ordinal => Ok(#variant_construction),
    }
}

#[cfg(test)]
mod tests {
    use serde::{Deserialize, Serialize};
    use serde_ordinal_derive::{DeserializeOrdinal, SerializeOrdinal};

    // ── Structs ──────────────────────────────────────────────────────────────

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    #[serde(transparent)]
    struct Inner {
        values: Vec<u64>,
    }

    #[derive(Debug, PartialEq, SerializeOrdinal, DeserializeOrdinal)]
    enum Item {
        First { a: u64 },
        Second { b: u64 },
        Third { c: u64, inner: Inner },
        Fourth { items: Vec<(u64, Inner)> },
        Fifth { text: String },
        Sixth(u64, String),
        Seventh,
    }

    // ── Serialization ────────────────────────────────────────────────────────

    #[test]
    fn serialize_first_variant() {
        let msg = Item::First { a: 42 };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[0,42]"#);
    }

    #[test]
    fn serialize_second_variant() {
        let msg = Item::Second { b: 7 };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[1,7]"#);
    }

    #[test]
    fn serialize_multiple_fields_preserves_order() {
        let msg = Item::Third {
            c: 3,
            inner: Inner {
                values: vec![1, 2, 3],
            },
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[2,3,[1,2,3]]"#);
    }

    #[test]
    fn serialize_with_vec_of_tuples() {
        let msg = Item::Fourth {
            items: vec![
                (1, Inner { values: vec![10] }),
                (2, Inner { values: vec![] }),
            ],
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[3,[[1,[10]],[2,[]]]]"#);
    }

    #[test]
    fn serialize_with_string() {
        let msg = Item::Fifth {
            text: "oops".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[4,"oops"]"#);
    }

    #[test]
    fn serialize_tuple_variant_multiple_fields() {
        let msg = Item::Sixth(99, "hello".to_string());
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[5,99,"hello"]"#);
    }

    #[test]
    fn serialize_unit_variant() {
        let msg = Item::Seventh;
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[6]"#);
    }

    // ── Deserialization ──────────────────────────────────────────────────────

    #[test]
    fn deserialize_unit_variant() {
        let json = r#"[6]"#;
        let msg: Item = serde_json::from_str(json).unwrap();
        assert_eq!(msg, Item::Seventh);
    }

    #[test]
    fn deserialize_struct_variant() {
        let json = r#"[0,42]"#;
        let msg: Item = serde_json::from_str(json).unwrap();
        assert_eq!(msg, Item::First { a: 42 });
    }

    #[test]
    fn deserialize_struct_variant_with_array() {
        let json = r#"[2,0,[1,2,3]]"#;
        let msg: Item = serde_json::from_str(json).unwrap();
        assert_eq!(
            msg,
            Item::Third {
                c: 0,
                inner: Inner {
                    values: vec![1, 2, 3],
                }
            }
        );
    }

    #[test]
    fn deserialize_tuple_variant() {
        let json = r#"[5,99,"hello"]"#;
        let msg: Item = serde_json::from_str(json).unwrap();
        assert_eq!(msg, Item::Sixth(99, "hello".to_string()));
    }

    // ── Deserialization error ────────────────────────────────────────────────

    #[test]
    fn deserialize_unknown_ordinal_errors() {
        let json = r#"[42]"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
        let err_msg = result.unwrap_err().to_string();
        assert!(err_msg.contains("unknown variant"));
    }

    #[test]
    fn deserialize_missing_ordinal_errors() {
        let json = r#"[]"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_missing_field_errors() {
        let json = r#"[0]"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_too_many_fields_errors() {
        let json = r#"[0,0,0]"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_ordinal_wrong_type_errors() {
        let json = r#"["0",0]"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    #[test]
    fn deserialize_not_a_sequence_errors() {
        let json = r#"{"a":1}"#;
        let result: Result<Item, _> = serde_json::from_str(json);
        assert!(result.is_err());
    }

    // ── Reverse (de)serialization ────────────────────────────────────────────

    #[test]
    fn reverse_deserialization() {
        let json = r#"[2,0,[1,2,3]]"#;
        let msg: Item = serde_json::from_str(json).unwrap();
        let ser = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, ser);
    }

    #[test]
    fn reverse_serialization() {
        let msg = Item::Fourth {
            items: vec![
                (1, Inner { values: vec![10] }),
                (2, Inner { values: vec![] }),
            ],
        };
        let json = serde_json::to_string(&msg).unwrap();
        let de: Item = serde_json::from_str(&json).unwrap();
        assert_eq!(msg, de);
    }

    // ── Zero-variant enum ────────────────────────────────────────────────────

    #[derive(SerializeOrdinal, DeserializeOrdinal)]
    enum Empty {}

    const _: () = {
        fn assert_serialize<T: Serialize>() {}
        fn assert_deserialize<'de, T: Deserialize<'de>>() {}

        let _ = assert_serialize::<Empty>;
        let _ = assert_deserialize::<Empty>;
    };
}
