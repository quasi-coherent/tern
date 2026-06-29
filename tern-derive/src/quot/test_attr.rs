use proc_macro2::TokenStream;
use syn::parse::{Parse, ParseStream};
use syn::{Result, Token};

use super::source::{Source, collect_sources, quot_migration_set};
use crate::ast::SourceFile;

/// Arguments of `#[tern::test(<expr>, <mode>)]`.
pub(super) struct TestArgs {
    /// Expression for the `TernTest` value.
    init: syn::Expr,
    mode: Mode,
}

/// What to run before the test body.
enum Mode {
    Apply,
    Revert,
    Setup(syn::LitStr),
}

impl Parse for TestArgs {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        if input.is_empty() {
            return Err(input.error(
                "expected a value implementing `TernTest` as the first \
                 argument",
            ));
        }
        let init = input.parse()?;
        let mut mode = None;
        while !input.is_empty() {
            input.parse::<Token![,]>()?;
            if input.is_empty() {
                break;
            }
            let name: syn::Ident = input.parse()?;
            let parsed = if name == "apply" {
                Mode::Apply
            } else if name == "revert" {
                Mode::Revert
            } else if name == "setup" {
                input.parse::<Token![=]>()?;
                Mode::Setup(input.parse()?)
            } else {
                return Err(syn::Error::new(
                    name.span(),
                    "expected `apply`, `revert`, or `setup = \"...\"`",
                ));
            };
            if mode.replace(parsed).is_some() {
                return Err(syn::Error::new(
                    name.span(),
                    "only one of `apply`, `revert`, or `setup` is allowed",
                ));
            }
        }
        Ok(Self { init, mode: mode.unwrap_or(Mode::Apply) })
    }
}

pub(super) fn quot_test(
    args: &TestArgs,
    mut item: syn::ItemFn,
) -> Result<TokenStream> {
    let test_ty = test_type(&item.sig)?.clone();
    let ident = item.sig.ident.clone();
    let init = &args.init;
    // Attributes like `#[ignore]` belong on the generated test.
    let attrs = std::mem::take(&mut item.attrs);

    let mut setup_mod = TokenStream::new();
    let run = match &args.mode {
        Mode::Apply => quote::quote! { suite.apply() },
        Mode::Revert => quote::quote! { suite.apply_then_revert() },
        Mode::Setup(dir) => {
            let module = quote::format_ident!("___{ident}_setup");
            setup_mod = quot_setup_mod(&module, dir, &test_ty)?;
            quote::quote! { suite.run_setup(#module::migration_set()) }
        },
    };

    Ok(quote::quote! {
        #setup_mod

        #[cfg(test)]
        #(#attrs)*
        #[::core::prelude::v1::test]
        fn #ident() {
            #item

            let t: #test_ty = #init;
            let base_url = t.___base_url();
            let keep_db = t.___keep_db();
            ::tern::testing::private::run_test(
                t,
                base_url,
                keep_db,
                async |suite| #run.await,
                async |suite| #ident(suite).await,
            );
        }
    })
}

/// Module having the setup directory's migrations.
///
/// The alias lets the source be generated just as it is for a `TernApp`.
fn quot_setup_mod(
    module: &syn::Ident,
    dir: &syn::LitStr,
    test_ty: &syn::Type,
) -> Result<TokenStream> {
    let files = SourceFile::from_source_dir(dir)?;
    let sources = collect_sources(files, dir.span())?;
    let app = quote::format_ident!("___App");
    let mods = sources.iter().map(|s| Source::quot_mods(s, &app));
    let set = quot_migration_set(&sources, &app);

    Ok(quote::quote! {
        #[cfg(test)]
        #[doc(hidden)]
        #[allow(non_snake_case)]
        mod #module {
            #[allow(unused_imports)]
            use super::*;

            #[allow(non_camel_case_types)]
            type #app =
                <#test_ty as ::tern::testing::private::TernTest>::App;

            #(#mods)*

            pub(super) fn migration_set()
            -> ::tern::private::MigrationSet<#app> {
                #set
            }
        }
    })
}

fn test_type(sig: &syn::Signature) -> Result<&syn::Type> {
    let expected = "expected `async fn(t: &TernTestSuite<T>)` where `T` \
                    implements `TernTest`";
    let mut inputs = sig.inputs.iter();
    if let (Some(syn::FnArg::Typed(arg)), None) = (inputs.next(), inputs.next())
        && let syn::Type::Reference(ty) = &*arg.ty
        && ty.mutability.is_none()
        && sig.asyncness.is_some()
        && let syn::Type::Path(suite) = &*ty.elem
        && let Some(segment) = suite.path.segments.last()
        && segment.ident == "TernTestSuite"
        && let syn::PathArguments::AngleBracketed(generics) = &segment.arguments
        && generics.args.len() == 1
        && let Some(syn::GenericArgument::Type(test_ty)) = generics.args.first()
    {
        return Ok(test_ty);
    }
    Err(syn::Error::new_spanned(sig, expected))
}
