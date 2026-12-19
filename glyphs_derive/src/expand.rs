use proc_macro2::TokenStream;
use quote::quote;
use syn::spanned::Spanned;
use syn::{Data, DataStruct, DeriveInput, Field, Fields, Generics, Ident};

use crate::wgsl_names;

pub fn expand(input: TokenStream) -> syn::Result<TokenStream> {
    let input: DeriveInput = syn::parse2(input)?;
    reject_generics(&input.generics)?;
    let fields = struct_fields(&input)?;
    let named = named_fields(fields)?;
    named.iter().try_for_each(check_field_name)?;
    Ok(implementation(&input.ident, &named))
}

fn reject_generics(generics: &Generics) -> syn::Result<()> {
    if generics.params.is_empty() && generics.where_clause.is_none() {
        return Ok(());
    }
    Err(syn::Error::new(
        generics.span(),
        "Settings cannot be derived for a generic struct: its WGSL is fixed",
    ))
}

fn struct_fields(input: &DeriveInput) -> syn::Result<&Fields> {
    match &input.data {
        Data::Struct(DataStruct { fields, .. }) => Ok(fields),
        Data::Enum(data) => Err(syn::Error::new(
            data.enum_token.span,
            "Settings cannot be derived for an enum, use a struct with named fields",
        )),
        Data::Union(data) => Err(syn::Error::new(
            data.union_token.span,
            "Settings cannot be derived for a union, use a struct with named fields",
        )),
    }
}

fn named_fields(fields: &Fields) -> syn::Result<Vec<&Field>> {
    match fields {
        Fields::Named(named) => Ok(named.named.iter().collect()),
        Fields::Unit => Ok(Vec::new()),
        Fields::Unnamed(unnamed) => Err(syn::Error::new(
            unnamed.span(),
            "Settings needs named fields: WGSL members have names",
        )),
    }
}

fn check_field_name(field: &&Field) -> syn::Result<()> {
    let Some(ident) = &field.ident else {
        return Ok(());
    };
    let name = wgsl_name(ident);
    match wgsl_names::rejection(&name) {
        None => Ok(()),
        Some(reason) => Err(syn::Error::new(
            ident.span(),
            format!("`{name}` cannot be a field of Settings, it is {reason}"),
        )),
    }
}

fn wgsl_name(ident: &Ident) -> String {
    ident.to_string().trim_start_matches("r#").to_string()
}

fn implementation(name: &Ident, fields: &[&Field]) -> TokenStream {
    let types: Vec<_> = fields.iter().map(|field| &field.ty).collect();
    let idents: Vec<_> = fields
        .iter()
        .filter_map(|field| field.ident.as_ref())
        .collect();
    let names: Vec<_> = idents.iter().map(|ident| wgsl_name(ident)).collect();
    quote! {
        impl ::glyphs::material::Settings for #name {
            const WORDS: usize =
                0 #(+ <#types as ::glyphs::material::Field>::WORDS)*;

            fn wgsl() -> ::std::string::String {
                ::glyphs::material::settings_wgsl(&[#(
                    ::glyphs::material::FieldInfo {
                        name: #names,
                        wgsl_type: <#types as ::glyphs::material::Field>::WGSL_TYPE,
                        words: <#types as ::glyphs::material::Field>::WORDS,
                        read: <#types as ::glyphs::material::Field>::wgsl_read,
                    },
                )*])
            }

            #[allow(unused_variables)]
            fn write(&self, words: &mut ::std::vec::Vec<u32>) {
                #(::glyphs::material::Field::write(&self.#idents, words);)*
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error_of(source: TokenStream) -> String {
        match expand(source) {
            Ok(_) => String::new(),
            Err(error) => error.to_string(),
        }
    }

    #[test]
    fn rejects_enums() {
        let message = error_of(quote! { enum Mode { A, B } });
        assert!(message.contains("enum"), "{message}");
    }

    #[test]
    fn rejects_tuple_structs() {
        let message = error_of(quote! { struct Pair(f32, f32); });
        assert!(message.contains("named fields"), "{message}");
    }

    #[test]
    fn rejects_generics() {
        let message = error_of(quote! { struct Wrapper<T> { value: T } });
        assert!(message.contains("generic"), "{message}");
    }

    #[test]
    fn rejects_keyword_fields() {
        let message = error_of(quote! { struct Bad { r#type: f32 } });
        assert!(message.contains("reserved"), "{message}");
        let message = error_of(quote! { struct Bad { r#loop: f32 } });
        assert!(message.contains("keyword"), "{message}");
    }

    #[test]
    fn rejects_double_underscore_fields() {
        let message = error_of(quote! { struct Bad { __x: f32 } });
        assert!(message.contains("__"), "{message}");
    }

    #[test]
    fn accepts_plain_structs() {
        assert!(expand(quote! { struct Fine { strength: f32 } }).is_ok());
        assert!(expand(quote! { struct Empty; }).is_ok());
    }
}
