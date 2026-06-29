use proc_macro2::TokenStream;
use syn::Result;
use syn::spanned::Spanned as _;

use crate::ast::{Container, ParseAttr};

pub(super) type TernAppContainer<'a> =
    Container<'a, TernAppDeriveAttr, TernAppFieldAttr>;

impl<'a> TernAppContainer<'a> {
    pub(super) fn new(input: &'a syn::DeriveInput) -> Result<Self> {
        Container::from_ast(input)
    }

    pub(super) fn quot_impl_tern_app(&self) -> Result<TokenStream> {
        let ident = self.ty.ident;
        let source = self.attrs.source(ident)?;
        let impl_ctx = self.quot_impl_migration_context()?;

        Ok(quote::quote! {
            #[doc(hidden)]
            const _: () = {
                #impl_ctx

                #[automatically_derived]
                impl ::tern::private::TernApp for #ident {
                    fn migration_set(
                        &mut self,
                    ) -> ::tern::private::MigrationSet<Self> {
                        #source::___migration_set()
                    }
                }
            };
        })
    }

    fn quot_impl_migration_context(&self) -> Result<TokenStream> {
        let ident = self.ty.ident;
        let exec_field =
            self.find_field("executor_via", |attrs| attrs.executor_via)?;
        let (exec_ty, exec_mut) = match exec_field {
            Some(field) => {
                let member = &field.member;
                let ty = field.ty;
                (quote::quote! { #ty }, quote::quote! { &mut self.#member })
            },
            None => (quote::quote! { Self }, quote::quote! { self }),
        };
        let history_table = self.attrs.quot_history_table();

        Ok(quote::quote! {
            #[automatically_derived]
            impl ::tern::private::MigrationContext for #ident {
                type Executor = #exec_ty;

                fn executor_mut(&mut self) -> &mut Self::Executor {
                    #exec_mut
                }

                fn history_table(&self) -> ::tern::private::HistoryRelid {
                    #history_table
                }
            }
        })
    }
}

#[derive(Default)]
pub(super) struct TernAppDeriveAttr {
    source: Option<syn::Path>,
    table: Option<syn::LitStr>,
    schema: Option<syn::LitStr>,
}

impl TernAppDeriveAttr {
    fn source(&self, ident: &syn::Ident) -> Result<&syn::Path> {
        self.source.as_ref().ok_or_else(|| {
            syn::Error::new(ident.span(), "missing required `source` attribute")
        })
    }

    fn quot_history_table(&self) -> TokenStream {
        let table = match &self.table {
            Some(t) => {
                quote::quote! { ::tern::private::HistoryRelid::new(#t) }
            },
            None => quote::quote! {
                <::tern::private::HistoryRelid
                    as ::core::default::Default>::default()
            },
        };
        match &self.schema {
            Some(s) => quote::quote! { #table.set_relschema(#s) },
            None => table,
        }
    }
}

impl ParseAttr<syn::DeriveInput> for TernAppDeriveAttr {
    fn attrs(
        input: &syn::DeriveInput,
    ) -> impl Iterator<Item = &syn::Attribute> {
        input.attrs.iter()
    }

    fn update(&mut self, attr: &syn::Attribute) -> Result<()> {
        if attr.path().is_ident("tern") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("schema") {
                    let parsed_schema: syn::LitStr = meta.value()?.parse()?;
                    self.schema = Some(parsed_schema);
                } else if meta.path.is_ident("table") {
                    let parsed_table: syn::LitStr = meta.value()?.parse()?;
                    self.table = Some(parsed_table);
                } else if meta.path.is_ident("source") {
                    let parsed_source =
                        meta.value()?.call(syn::Path::parse_mod_style)?;
                    self.source = Some(parsed_source);
                } else {
                    Err(syn::Error::new(
                        attr.span(),
                        "unknown `tern` attribute",
                    ))?;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct TernAppFieldAttr {
    executor_via: bool,
}

impl ParseAttr<syn::Field> for TernAppFieldAttr {
    fn attrs(input: &syn::Field) -> impl Iterator<Item = &syn::Attribute> {
        input.attrs.iter()
    }

    fn update(&mut self, attr: &syn::Attribute) -> Result<()> {
        if attr.path().is_ident("tern") {
            attr.parse_nested_meta(|meta| {
                // If the field has `#[tern(executor_via)]` then the parsed
                // `internal::ast::Field<'a, TernAppFieldAttr>` will
                // have `field.attrs.executor_via = true`.
                if meta.path.is_ident("executor_via") {
                    self.executor_via = true;
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}
