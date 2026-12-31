use proc_macro2::{Span, TokenStream};
use std::collections::BTreeMap;
use syn::Result;

use super::migration::quot_migration_fn;
use crate::ast::{Extension, MigrationType, SourceFile};

pub(super) enum Source {
    Simple(SourceFile),
    UpDown(SourceFile, SourceFile),
}

impl Source {
    // `version_files` is all migration sources that have the given `version`.
    // Expected behavior is that this `Vec` has at most two elements.
    // It _could_ have more than that (if there are duplicates) and this is the
    // function that catches that error.
    fn new(
        version: i64,
        mut version_files: Vec<SourceFile>,
        span: Span,
    ) -> Result<Self> {
        let err = |msg: String| Err(syn::Error::new(span, msg));

        match &version_files[..] {
            [] => return err(format!("missing version {version}")),
            [m] if !m.is_simple() => {
                return err(format!(
                    "version {version} needs both an up and a down migration"
                ));
            },
            [m1, m2] if !m1.is_pair(m2) => {
                return err(format!(
                    "version {version} has two files that are not a pair: \
                     expected U{version}__<name> and D{version}__<name>"
                ));
            },
            [_, _, _, ..] => {
                return err(format!("found duplicate version {version}"));
            },
            _ => {},
        }

        let Some(first) = version_files.pop() else {
            // We already checked this, but do it again to catch the error if,
            // e.g., the above match statement got reordered making the empty
            // check get skipped.
            return err(format!("missing version {version}"));
        };
        Ok(match version_files.pop() {
            Some(v) if v.typ == MigrationType::Up => Self::UpDown(v, first),
            Some(v) => Self::UpDown(first, v),
            _ => Self::Simple(first),
        })
    }

    fn is_simple(&self) -> bool {
        matches!(self, Self::Simple(_))
    }

    pub(super) fn quot_mods(&self, app: &syn::Ident) -> TokenStream {
        match self {
            Self::Simple(file) => quot_mod(file, app),
            Self::UpDown(up, down) => {
                let up = quot_mod(up, app);
                let down = quot_mod(down, app);
                quote::quote! { #up #down }
            },
        }
    }

    pub(super) fn quot_boxed(&self) -> TokenStream {
        match self {
            Self::Simple(file) => {
                let module = &file.module;
                quote::quote! { #module::___migration().boxed_simple() }
            },
            Self::UpDown(up, down) => {
                let up = &up.module;
                let down = &down.module;
                quote::quote! {
                    #up::___migration()
                        .with_down::<#down::___Resolve>()
                        .boxed_up_down()
                }
            },
        }
    }
}

pub(super) fn collect_sources(
    files: impl IntoIterator<Item = Result<SourceFile>>,
    span: Span,
) -> Result<Vec<Source>> {
    let mut versions: BTreeMap<i64, Vec<SourceFile>> = BTreeMap::new();
    for file in files {
        let file = file?;
        versions.entry(file.version).or_default().push(file);
    }

    if let Some((expected, _)) =
        (1..).zip(versions.keys()).find(|(expected, v)| expected != *v)
    {
        return Err(syn::Error::new(
            span,
            format!(
                "expected contiguous versions starting with 1: missing {expected}"
            ),
        ));
    }

    let sources = versions
        .into_iter()
        .map(|(version, files)| Source::new(version, files, span))
        .collect::<Result<Vec<_>>>()?;

    if sources.windows(2).any(|w| w[0].is_simple() != w[1].is_simple()) {
        return Err(syn::Error::new(span, mixed_msg()));
    }

    Ok(sources)
}

pub(super) fn quot_migration_set(
    sources: &[Source],
    app: &syn::Ident,
) -> TokenStream {
    let boxed = sources.iter().map(Source::quot_boxed);
    quote::quote! {
        <::tern::private::MigrationSetBuilder<#app>
            as ::core::default::Default>::default()
            #(.with(#boxed))*
            .build()
            .expect("migration set validated by `tern`")
    }
}

fn mixed_msg() -> String {
    "invalid migration set: cannot mix up/down with up-only".into()
}

fn quot_mod(file: &SourceFile, app: &syn::Ident) -> TokenStream {
    let SourceFile { path, module, .. } = file;
    match file.ext {
        Extension::Rs => quote::quote! {
            #[doc(hidden)]
            #[allow(non_snake_case)]
            #[path = #path]
            mod #module;
        },
        Extension::Sql => {
            let ident = syn::Ident::new("Sql", Span::call_site());
            let migration_fn = quot_migration_fn(file, &ident);
            quote::quote! {
                #[doc(hidden)]
                #[allow(non_snake_case)]
                mod #module {
                    pub(super) struct #ident;

                    #[automatically_derived]
                    impl ::tern::private::ResolveQuery for #ident {
                        type Ctx = super::#app;

                        async fn init(
                            _: &mut Self::Ctx,
                        ) -> ::tern::private::TernResult<Self> {
                            ::core::result::Result::Ok(Self)
                        }

                        async fn resolve(
                            &self,
                            _: &mut Self::Ctx,
                        ) -> ::tern::private::TernResult<::tern::private::Query> {
                            Self::show()
                        }

                        fn show()
                        -> ::tern::private::TernResult<::tern::private::Query> {
                            ::tern::private::Query::from_sql(
                                ::core::include_str!(#path),
                            )
                        }
                    }

                    #migration_fn
                }
            }
        },
    }
}
