use proc_macro2::TokenStream;
use syn::Result;

mod migration;
mod migration_source;
mod source;
mod tern_app;
mod tern_test;
mod test_attr;

pub(super) fn expand_impl_migration(
    input: &syn::DeriveInput,
) -> Result<TokenStream> {
    migration::MigrationContainer::new(input)?.quot_migration()
}

pub(super) fn expand_migration_source(app: &syn::Ident) -> Result<TokenStream> {
    migration_source::quot_migration_source(app)
}

pub(super) fn expand_impl_tern_app(
    input: &syn::DeriveInput,
) -> Result<TokenStream> {
    tern_app::TernAppContainer::new(input)?.quot_impl_tern_app()
}

pub(super) fn expand_impl_tern_test(
    input: &syn::DeriveInput,
) -> Result<TokenStream> {
    tern_test::TernTestContainer::new(input)?.quot_impl_tern_test()
}

pub(super) fn expand_test(
    args: TokenStream,
    item: TokenStream,
) -> Result<TokenStream> {
    let args = syn::parse2(args)?;
    let item = syn::parse2(item)?;
    test_attr::quot_test(&args, item)
}
