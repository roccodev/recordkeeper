use proc_macro2::TokenStream;

use quote::{quote, ToTokens};
use syn::punctuated::Punctuated;
use syn::{parse_macro_input, Data, DeriveInput, Expr, Field, Meta, Token};

struct FieldVisitor<'ast> {
    field: &'ast Field,
    location: Option<TokenStream>,
    assert_fn: Option<TokenStream>,
    assert_error: Option<TokenStream>,
    min_version: Option<TokenStream>
}

impl<'ast> FieldVisitor<'ast> {
    fn parser_tokens(&self) -> TokenStream {
        let var_name = &self.field.ident;
        let type_ident = &self.field.ty;

        let loc_code = self.location.as_ref().map(|loc| {
            quote! {   
                #[cfg(debug_assertions)]
                {
                    let current = __IN_BYTES.stream_position()? - __BASE_OFFSET;
                    if #loc < current {
                        panic!("New location 0x{:x} is lower than current location 0x{:x} for field {}",
                            #loc, current, stringify!(#var_name));
                    }
                }
                __IN_BYTES.seek(std::io::SeekFrom::Start(__BASE_OFFSET + #loc))?;  
            }
        });

        let assert_error = self.assert_error.clone().unwrap_or_else(|| {
            let assert_fn = self.assert_fn.clone().unwrap_or_else(|| quote! { () });
            quote! {
                crate::error::SaveError::AssertionError(format!("(Actual) {:?} != (Expected) {:?}",
                    ACTUAL, stringify!(#assert_fn)))
            }
        });

        let assert_code = self.assert_fn.as_ref().map(|f| {
            quote! {
                let ACTUAL = #var_name;
                if !(#f)(ACTUAL) {
                    return Err(#assert_error)
                }
            }
        });

        let version_replace = self.field.ty.to_token_stream().to_string().contains("SaveVersion").then(|| {
            quote! { __SAVE_VERSION = #var_name; }
        });

        let inner = quote! {
            let __SIZE = <#type_ident as crate::io::SaveBin>::size(__SAVE_VERSION);
            let __POS_BEFORE_READ = __IN_BYTES.stream_position()?;
            let #var_name = <#type_ident as crate::io::SaveBin>::read(__IN_BYTES, __SAVE_VERSION)?;
            __IN_BYTES.seek(std::io::SeekFrom::Start(__POS_BEFORE_READ + __SIZE as u64))?;
            #assert_code
            #version_replace
            #var_name
        };

        match self.min_version.as_ref() {
            Some(ver) => quote! {
                #loc_code
                let #var_name = if __SAVE_VERSION >= #ver {
                    #inner
                } else {
                    Default::default()
                };
            },
            None => quote! {
                #loc_code
                let #var_name = { #inner };
            }
        }
    }

    fn writer_tokens(&self) -> TokenStream {
        let name = &self.field.ident;
        let field_type = self.field.ty.to_token_stream();

        let loc_code = self.location.as_ref().map(|loc| {
            quote! {
                __POS = #loc;
            }
        });

        let version_check = match self.min_version.as_ref() {
            Some(ver) => quote! {
                __SAVE_VERSION >= #ver
            },
            None => quote! { true }
        };

        quote! {
            #loc_code
            if #version_check {
                let __TMP_BYTES = &mut __OUT_BYTES[__POS..];
                self. #name .write(__TMP_BYTES, __SAVE_VERSION)?;
                __POS += <#field_type as crate::io::SaveBin>::size(__SAVE_VERSION);
            }
        }
    }

    fn size_calc_tokens(&self) -> TokenStream {
        let type_ident = &self.field.ty;
        let field_name = self.field.ident.to_token_stream();

        let version_check = match self.min_version.as_ref() {
            Some(ver) => quote! {
                __SAVE_VERSION >= #ver
            },
            None => quote! { true }
        };

        match &self.location {
            Some(loc) => quote! {
                #[cfg(debug_assertions)]
                if #loc < current_loc {
                    panic!("New location 0x{:x} is lower than current location 0x{:x} for field {}",
                        #loc, current_loc, stringify!(#field_name));
                }
                if #version_check {
                    let _size = <#type_ident as crate::io::SaveBin>::size(__SAVE_VERSION);
                    size += _size + #loc - current_loc;
                    current_loc = #loc + _size;
                }
            },
            None => quote! {
                if #version_check {
                    let _size = <#type_ident as crate::io::SaveBin>::size(__SAVE_VERSION);
                    size += _size;
                    current_loc += _size;
                }
            },
        }
    }

    fn model_gen_tokens(&self) -> TokenStream {
        let type_ident = &self.field.ty;
        let field_name = self.field.ident.to_token_stream();

        let model_gen = quote! {
            let _size = <#type_ident as crate::io::SaveBin>::size(__SAVE_VERSION);
            let _type = <#type_ident as recordkeeper_data_model::Model>::model(__SAVE_VERSION);
        };

        let version_check = match self.min_version.as_ref() {
            Some(ver) => quote! {
                __SAVE_VERSION >= #ver
            },
            None => quote! { true }
        };

        match &self.location {
            Some(loc) => quote! {
                if #loc < current_loc {
                    panic!("New location 0x{:x} is lower than current location 0x{:x} for field {}",
                        #loc, current_loc, stringify!(#field_name));
                }
                if #version_check {
                    #model_gen;
                    __BUILDER.add_field(stringify!(#field_name), _type, #loc, _size);
                    size += _size + #loc - current_loc;
                    current_loc = #loc + _size;
                }
            },
            None => quote! {
                if #version_check {
                    #model_gen;
                    __BUILDER.add_field(stringify!(#field_name), _type, current_loc, _size);
                    size += _size;
                    current_loc += _size;
                }
            },
        }
    }
}

pub fn derive_save_deserialize(item: proc_macro::TokenStream) -> proc_macro::TokenStream {
    let item = parse_macro_input!(item as DeriveInput);

    let name = &item.ident;

    let (impl_generics, ty_generics, where_clause) = item.generics.split_for_impl();

    let item_struct = match item.data {
        Data::Struct(str) => str,
        _ => panic!("SaveBin can only be derived on structs"),
    };

    let expected_size = item
        .attrs
        .iter()
        .find(|a| a.path().is_ident("size"))
        .map(|a| match &a.meta {
            Meta::List(l) => l.tokens.clone(),
            _ => panic!("syntax: #[size(N)]"),
        });

    let field_visitors = item_struct
        .fields
        .iter()
        .map(|f| {
            let mut loc = None;
            let mut assert = None;
            let mut assert_error = None;
            let mut min_version = None;

            for attr in &f.attrs {
                let path = attr.path();
                let list = match &attr.meta {
                    Meta::List(list) => list,
                    _ => continue,
                };
                if path.is_ident("loc") {
                    loc = Some(list.tokens.clone());
                } else if path.is_ident("assert") {
                    let parts: Punctuated<Expr, Token!(,)> = list.parse_args_with(Punctuated::parse_terminated)
                    .expect(
                        "syntax: #[assert(EXPECTED_VALUE)], or #[assert(EXPECTED, custom_error)",
                    );
                    let mut parts = parts.into_iter();
                    let val = parts.next().unwrap().into_token_stream();
                    assert = Some(quote! { |v| v == #val });
                    assert_error = parts.next().map(ToTokens::into_token_stream);
                } else if path.is_ident("assert_fn") {
                    let parts: Punctuated<Expr, Token!(,)> = list.parse_args_with(Punctuated::parse_terminated)
                    .expect(
                        "syntax: #[assert_fn(|v| expr)], or #[assert_fn(|v| expr, custom_error)",
                    );
                    let mut parts = parts.into_iter();
                    assert = Some(parts.next().unwrap().into_token_stream());
                    assert_error = parts.next().map(ToTokens::into_token_stream);
                } else if path.is_ident("min_version") {
                    let id = list.tokens.clone();
                    min_version = Some(quote! { crate::SaveVersion::Known(#id) });
                }
            }

            FieldVisitor {
                field: f,
                location: loc,
                assert_fn: assert,
                assert_error,
                min_version
            }
        })
        .collect::<Vec<_>>();

    let parsers = field_visitors
        .iter()
        .flat_map(|v| v.parser_tokens())
        .collect::<TokenStream>();

    let writers = field_visitors
        .iter()
        .flat_map(|v| v.writer_tokens())
        .collect::<TokenStream>();

    let size_calc = field_visitors
        .iter()
        .flat_map(|v| v.size_calc_tokens())
        .collect::<TokenStream>();

    let model_generators = field_visitors
        .iter()
        .flat_map(|v| v.model_gen_tokens())
        .collect::<TokenStream>();

    let extra_size = expected_size.map(|size| {
        quote! {
            #[cfg(debug_assertions)]
            if size > #size {
                panic!("Struct {} too large, can't add padding. Expected max {} bytes, found {}.",
                    stringify!(#name), #size, size);
            }
            size = #size;
        }
    });

    let field_names: Vec<_> = field_visitors
        .iter()
        .map(|v| v.field.ident.as_ref().unwrap())
        .collect();

    let out = quote! {
        impl #impl_generics crate::io::SaveBin for #name #ty_generics #where_clause {
            type ReadError = crate::error::SaveError;
            type WriteError = crate::error::SaveError;

            fn read(__IN_BYTES: &mut std::io::Cursor::<&[u8]>, mut __SAVE_VERSION: crate::SaveVersion) -> Result<Self, Self::ReadError> {
                use std::io::Seek;
                // Set up relative positions for start of struct.
                let __BASE_OFFSET = __IN_BYTES.stream_position()?;

                #parsers

                let __SIZE = <Self as crate::io::SaveBin>::size(__SAVE_VERSION);
                __IN_BYTES.seek(std::io::SeekFrom::Start(__BASE_OFFSET + __SIZE as u64))?;

                Ok(Self { #(#field_names),*})
            }

            fn write(&self, mut __OUT_BYTES: &mut [u8], __SAVE_VERSION: crate::SaveVersion) -> Result<(), Self::WriteError> {
                let mut __POS = 0;
                #writers
                Ok(())
            }

            fn size(__SAVE_VERSION: crate::SaveVersion) -> usize { // TODO: const?
                let mut current_loc: usize = 0;
                let mut size: usize = 0;

                #size_calc
                #extra_size

                size
            }
        }

        impl #impl_generics recordkeeper_data_model::Model for #name #ty_generics #where_clause {
            fn model(__SAVE_VERSION: recordkeeper_data_model::ModelVersion) -> recordkeeper_data_model::TypeModel {
                let mut current_loc: usize = 0;
                let mut size: usize = 0;
                use std::any::TypeId;
                let mut __BUILDER = recordkeeper_data_model::StructModel::new_builder(
                    stringify!(#name),
                    TypeId::of::<Self>()
                );
                #model_generators
                let end_size = size;
                #extra_size
                if size > end_size {
                    __BUILDER.set_total_len(size);
                }
                recordkeeper_data_model::TypeModel::Struct(Box::new(__BUILDER.build()))
            }
        }
    };

    out.into()
}
