//! Compile-time epistemic state attributes (AGENTS.md R3 & Gate G6).

use proc_macro::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Expr, ExprLit, ItemFn, Lit, MetaNameValue, Token, parse_macro_input};

struct KvArgs(Vec<(String, String)>);

impl Parse for KvArgs {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let items = Punctuated::<MetaNameValue, Token![,]>::parse_terminated(input)?;
        let mut pairs = Vec::with_capacity(items.len());
        for item in items {
            let key = item
                .path
                .get_ident()
                .map(ToString::to_string)
                .ok_or_else(|| syn::Error::new_spanned(&item.path, "expected identifier"))?;
            let Expr::Lit(ExprLit {
                lit: Lit::Str(s), ..
            }) = &item.value
            else {
                return Err(syn::Error::new_spanned(
                    &item.value,
                    "expected string literal",
                ));
            };
            pairs.push((key, s.value()));
        }
        Ok(Self(pairs))
    }
}

fn req<'a>(args: &'a KvArgs, key: &str, attr: &str) -> Result<&'a str, TokenStream> {
    match args.0.iter().find(|(k, _)| k == key) {
        Some((_, v)) if !v.trim().is_empty() => Ok(v.as_str()),
        _ => {
            let msg = format!("#[{attr}] requires non-empty `{key} = \"...\"`");
            Err(quote! { compile_error!(#msg); }.into())
        }
    }
}

#[proc_macro_attribute]
pub fn verified(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(attr as KvArgs);
    let func = parse_macro_input!(item as ItemFn);
    let (Ok(c), Ok(o), Ok(b), Ok(d)) = (
        req(&args, "clause", "verified"),
        req(&args, "oracle", "verified"),
        req(&args, "by", "verified"),
        req(&args, "on", "verified"),
    ) else {
        return quote! { compile_error!("#[verified] requires clause, oracle, by, on"); }.into();
    };
    let doc = format!("Verified `{c}` — oracle: {o} (reviewed by {b} on {d}).");
    quote! { #[doc = #doc] #func }.into()
}

#[proc_macro_attribute]
pub fn unverified(attr: TokenStream, item: TokenStream) -> TokenStream {
    let args = parse_macro_input!(attr as KvArgs);
    let func = parse_macro_input!(item as ItemFn);
    let (Ok(r), Ok(q)) = (
        req(&args, "reason", "unverified"),
        req(&args, "question", "unverified"),
    ) else {
        return quote! { compile_error!("#[unverified] requires reason and question"); }.into();
    };
    let doc = format!("UNVERIFIED ({r}) — open question: {q}");
    let note = format!("UNVERIFIED normative function ({r}). Question: {q}");
    quote! { #[doc = #doc] #[deprecated(note = #note)] #func }.into()
}
