use proc_macro::TokenStream;

mod save_bin;

#[proc_macro_derive(SaveBin, attributes(loc, assert, assert_fn, size, min_version))]
pub fn derive_save_deserialize(item: TokenStream) -> TokenStream {
    save_bin::derive_save_deserialize(item)
}
