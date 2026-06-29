use proc_macro2::TokenStream;
use syn::Result;

use crate::ast::{Container, Extension, SkipParseAttr, SourceFile};

pub(super) type MigrationContainer<'a> =
    Container<'a, SkipParseAttr, SkipParseAttr>;

impl<'a> MigrationContainer<'a> {
    pub(super) fn new(input: &'a syn::DeriveInput) -> Result<Self> {
        Container::from_ast(input)
    }

    pub(super) fn quot_migration(&self) -> Result<TokenStream> {
        let ident = self.ty.ident;
        let source = SourceFile::from_spanned(ident)?;
        if source.ext != Extension::Rs {
            return Err(syn::Error::new(
                ident.span(),
                "expected a .rs migration source file",
            ));
        }
        Ok(quot_migration_fn(&source, ident))
    }
}

pub(super) fn quot_migration_fn(
    source: &SourceFile,
    ident: &syn::Ident,
) -> TokenStream {
    let version = source.version;
    let description = &source.description;
    quote::quote! {
        #[doc(hidden)]
        pub(super) type ___Resolve = #ident;

        #[doc(hidden)]
        pub(super) fn ___migration()
        -> ::tern::private::DynamicMigration<#ident> {
            ::tern::private::DynamicMigration::simple(
                ::tern::private::MigrationId::new(#version, #description),
            )
        }
    }
}
