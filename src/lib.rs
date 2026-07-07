//! A procedural macro for serializing enums by their ordinal (position).
//!
//! This macro derives `serde::ser::Serialize` for enums, encoding each variant
//! as a tuple with the variant's ordinal as the first element.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{Data, DeriveInput, Fields, parse_macro_input};

/// Derives `serde::ser::Serialize` for enums, serializing each variant as a tuple
/// where the first element is the variant's ordinal (0-indexed position) and
/// remaining elements are the variant's fields.
///
/// # Example
///
/// ```ignore
/// #[derive(SerializeOrdinal)]
/// enum Message {
///     Init { user_id: u64 },
///     Ping(u64),
///     Pong,
/// }
///
/// let msg = Message::Init { user_id: 42 };
/// // Serializes to: [0, 42]
/// ```
///
/// # Limitations
///
/// - Only works on enums (not structs or unions)
/// - Supports at most 256 variants (ordinal is `u8`)
///
/// # Panics
///
/// Panics at compile time if the enum has more than 256 variants.
#[proc_macro_derive(SerializeOrdinal)]
pub fn derive_serialize_ordinal(input: TokenStream) -> TokenStream {
    // Parse input
    let input = parse_macro_input!(input as DeriveInput);

    // Check if the input is an enum,
    // else throw a compile error.
    let data_enum = match &input.data {
        Data::Enum(data_enum) => data_enum,
        _ => {
            return syn::Error::new_spanned(
                &input.ident,
                "SerializeOrdinal can only be derived for enums",
            )
            .to_compile_error()
            .into();
        }
    };

    // Check if the amount of fields is
    // less than or equal to 256.
    if data_enum.variants.len() > u8::MAX as usize + 1 {
        return syn::Error::new_spanned(
            &input.ident,
            "SerializeOrdinal supports at most 256 variants (u8 discriminant)",
        )
        .to_compile_error()
        .into();
    }

    let enum_ident = &input.ident;

    // For each enum variant,
    // build a serialization arm.
    let arms: Vec<TokenStream2> = data_enum
        .variants
        .iter()
        .enumerate()
        .map(|(index, variant)| {
            let (pattern, fields) = field_bindings(&variant.fields);

            let ordinal = index as u8; // Safe cast due to earlier check
            // Create an iterator of the ordinal + the variant's fields
            let elements: Vec<TokenStream2> = std::iter::once(quote! { #ordinal })
                .chain(fields.iter().map(|f| quote! { #f }))
                .collect();

            build_serialize_arm(enum_ident, &variant.ident, pattern, elements)
        })
        .collect();

    // Generate match expression
    let match_expr = if arms.is_empty() {
        quote! { match *self {} }
    } else {
        quote! {
            match self {
                #(#arms)*
            }
        }
    };

    // Implement `Serialize` for the given enum
    let expanded = quote! {
        impl serde::ser::Serialize for #enum_ident {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: serde::ser::Serializer,
            {
                #match_expr
            }
        }
    };

    expanded.into()
}

/// Extracts field identifiers and generates the appropriate destructuring pattern
/// for a variant, regardless of whether it's a named struct, tuple, or unit variant.
///
/// Returns a tuple of (pattern, field_idents) where pattern is the destructuring syntax
/// and field_idents are the bound variable names for each field.
fn field_bindings(fields: &Fields) -> (TokenStream2, Vec<syn::Ident>) {
    match fields {
        // Struct
        Fields::Named(fields_named) => {
            // Get field identifiers
            let idents: Vec<syn::Ident> = fields_named
                .named
                .iter()
                .map(|f| f.ident.clone().expect("named field must have ident"))
                .collect();
            // Define struct pattern
            let pattern = quote! { { #(#idents),* } };
            (pattern, idents)
        }
        // Tuple struct
        Fields::Unnamed(fields_unnamed) => {
            // Get field identifiers
            let idents: Vec<syn::Ident> = (0..fields_unnamed.unnamed.len())
                .map(|i| format_ident!("field_{}", i))
                .collect();
            // Define tuple pattern
            let pattern = quote! { ( #(#idents),* ) };
            (pattern, idents)
        }
        // Unit struct
        Fields::Unit => (quote! {}, vec![]),
    }
}

/// Generates a single match arm that serializes a variant as a tuple containing
/// its ordinal followed by its fields.
///
/// The generated code assumes `serializer` is in scope (provided by the `serialize` method).
fn build_serialize_arm(
    enum_ident: &syn::Ident,
    variant_ident: &syn::Ident,
    pattern: proc_macro2::TokenStream,
    elements: Vec<proc_macro2::TokenStream>,
) -> proc_macro2::TokenStream {
    let count = elements.len();
    quote! {
        // Match arm for enum variant
        #enum_ident::#variant_ident #pattern => {
            // Create a tuple serializer with capacity for ordinal + fields.
            // The parameter `serializer` is in scope due to function definition.
            let mut tup = serde::ser::Serializer::serialize_tuple(serializer, #count)?;
            // Serialize each element (ordinal + fields)
            #(
                serde::ser::SerializeTuple::serialize_element(&mut tup, &#elements)?;
            )*
            serde::ser::SerializeTuple::end(tup)
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::{Serialize, Serializer};
    use serialize_ordinal_derive::SerializeOrdinal;

    #[derive(Clone)]
    struct Lobby {
        players: Vec<u64>,
    }

    impl Serialize for Lobby {
        fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            self.players.serialize(s)
        }
    }

    #[derive(SerializeOrdinal)]
    enum ServerMessage {
        Init { user_id: u64 },
        LobbyCreated { id: u64 },
        GameUpdate { id: u64, lobby: Lobby },
        LobbyUpdate { lobbies: Vec<(u64, Lobby)> },
        Error { message: String },
        Ping(u64, String),
        Pong,
    }

    #[test]
    fn struct_variant_first_discriminant() {
        let msg = ServerMessage::Init { user_id: 42 };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[0,42]"#);
    }

    #[test]
    fn struct_variant_second_discriminant() {
        let msg = ServerMessage::LobbyCreated { id: 7 };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[1,7]"#);
    }

    #[test]
    fn struct_variant_multiple_fields_preserves_order() {
        let msg = ServerMessage::GameUpdate {
            id: 3,
            lobby: Lobby {
                players: vec![1, 2, 3],
            },
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[2,3,[1,2,3]]"#);
    }

    #[test]
    fn struct_variant_with_vec_of_tuples() {
        let msg = ServerMessage::LobbyUpdate {
            lobbies: vec![
                (1, Lobby { players: vec![10] }),
                (2, Lobby { players: vec![] }),
            ],
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[3,[[1,[10]],[2,[]]]]"#);
    }

    #[test]
    fn struct_variant_string_field() {
        let msg = ServerMessage::Error {
            message: "oops".to_string(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[4,"oops"]"#);
    }

    #[test]
    fn tuple_variant_multiple_fields() {
        let msg = ServerMessage::Ping(99, "hello".to_string());
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[5,99,"hello"]"#);
    }

    #[test]
    fn unit_variant() {
        let msg = ServerMessage::Pong;
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"[6]"#);
    }

    // Separate small enum to test discriminant numbering independent of the big enum above
    #[derive(SerializeOrdinal)]
    enum Mixed {
        A,
        B(u8),
        C { x: u8, y: u8 },
    }

    #[test]
    fn mixed_kinds_in_one_enum() {
        assert_eq!(serde_json::to_string(&Mixed::A).unwrap(), r#"[0]"#);
        assert_eq!(serde_json::to_string(&Mixed::B(5)).unwrap(), r#"[1,5]"#);
        assert_eq!(
            serde_json::to_string(&Mixed::C { x: 1, y: 2 }).unwrap(),
            r#"[2,1,2]"#
        );
    }

    #[derive(SerializeOrdinal)]
    enum Empty {}

    #[test]
    fn empty_enum_compiles() {
        // No values of `Empty` can exist, so this just asserts the `derive`
        // compiles cleanly for a zero-variant enum.
        fn _assert_serialize<T: serde::Serialize>() {}
        _assert_serialize::<Empty>();
    }
}
