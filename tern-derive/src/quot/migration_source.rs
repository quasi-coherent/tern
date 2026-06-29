use proc_macro2::{Span, TokenStream};
use syn::Result;

use crate::ast::SourceFile;
use crate::quot::source;

pub(super) fn quot_migration_source(app: &syn::Ident) -> Result<TokenStream> {
    let files = SourceFile::from_call_site()?;
    let sources = source::collect_sources(files, Span::call_site())?;
    let mods = sources.iter().map(|s| s.quot_mods(app));
    let set = source::quot_migration_set(&sources, app);

    Ok(quote::quote! {
        #(#mods)*

        #[doc(hidden)]
        pub(crate) fn ___migration_set() -> ::tern::private::MigrationSet<#app> {
            #set
        }
    })
}
