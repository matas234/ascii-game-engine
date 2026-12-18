use proc_macro::TokenStream;

#[proc_macro_derive(Settings)]
pub fn derive_settings(_input: TokenStream) -> TokenStream {
    TokenStream::new()
}
