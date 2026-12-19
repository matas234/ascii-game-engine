mod expand;
mod wgsl_names;

use proc_macro::TokenStream;

#[proc_macro_derive(Settings)]
pub fn derive_settings(input: TokenStream) -> TokenStream {
    match expand::expand(input.into()) {
        Ok(tokens) => tokens,
        Err(error) => error.into_compile_error(),
    }
    .into()
}
