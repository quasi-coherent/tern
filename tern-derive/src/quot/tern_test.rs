use proc_macro2::TokenStream;
use syn::Result;

use crate::ast::{Container, ParseAttr};

const DEFAULT_ENV: &str = "TT_DB_URL";

pub(super) type TernTestContainer<'a> =
    Container<'a, TernTestDeriveAttr, TernTestFieldAttr>;

impl<'a> TernTestContainer<'a> {
    pub(super) fn new(input: &'a syn::DeriveInput) -> Result<Self> {
        Container::from_ast(input)
    }

    pub(super) fn quot_impl_tern_test(&self) -> Result<TokenStream> {
        let ident = self.ty.ident;
        let field = self
            .find_field("options_via", |attrs| attrs.options_via)?
            .ok_or_else(|| {
                syn::Error::new(
                    ident.span(),
                    "missing required field with `#[tern(options_via)]`",
                )
            })?;
        let member = &field.member;
        let opts = field.ty;
        let base_url = self.attrs.quot_base_url();
        let keep_db = self.attrs.keep_db;

        Ok(quote::quote! {
            #[doc(hidden)]
            const _: () = {
                #[automatically_derived]
                impl ::tern::testing::private::TernTest for #ident {
                    type App = <#opts as ::tern::private::AppOptions>::App;
                    type Options = #opts;

                    fn new_options(&self) -> Self::Options {
                        <#opts as ::core::clone::Clone>::clone(&self.#member)
                    }
                }

                #[automatically_derived]
                #[allow(dead_code)]
                impl #ident {
                    #[doc(hidden)]
                    pub(crate) fn ___base_url(
                        &self,
                    ) -> ::tern::private::TernResult<::tern::private::ConnStr> {
                        #base_url
                    }

                    #[doc(hidden)]
                    pub(crate) fn ___keep_db(&self) -> bool {
                        #keep_db
                    }
                }
            };
        })
    }
}

#[derive(Default)]
pub(super) struct TernTestDeriveAttr {
    env: Option<syn::LitStr>,
    db_url: Option<syn::LitStr>,
    keep_db: bool,
}

impl TernTestDeriveAttr {
    fn quot_base_url(&self) -> TokenStream {
        if let Some(url) = &self.db_url {
            return quote::quote! {
                ::core::result::Result::Ok(
                    ::tern::private::ConnStr::new(#url),
                )
            };
        }
        let env = self
            .env
            .as_ref()
            .map_or_else(|| DEFAULT_ENV.to_string(), syn::LitStr::value);
        quote::quote! { ::tern::testing::private::base_url_from_env(#env) }
    }
}

impl ParseAttr<syn::DeriveInput> for TernTestDeriveAttr {
    fn attrs(
        input: &syn::DeriveInput,
    ) -> impl Iterator<Item = &syn::Attribute> {
        input.attrs.iter()
    }

    fn update(&mut self, attr: &syn::Attribute) -> Result<()> {
        if attr.path().is_ident("tern") {
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("env") {
                    self.env = Some(meta.value()?.parse()?);
                } else if meta.path.is_ident("db_url") {
                    self.db_url = Some(meta.value()?.parse()?);
                } else if meta.path.is_ident("keep_db") {
                    self.keep_db = true;
                } else {
                    return Err(
                        meta.error("expected `env`, `db_url`, or `keep_db`")
                    );
                }
                if self.env.is_some() && self.db_url.is_some() {
                    return Err(
                        meta.error("only one of `env` or `db_url` is allowed")
                    );
                }
                Ok(())
            })?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct TernTestFieldAttr {
    options_via: bool,
}

impl ParseAttr<syn::Field> for TernTestFieldAttr {
    fn attrs(input: &syn::Field) -> impl Iterator<Item = &syn::Attribute> {
        input.attrs.iter()
    }

    fn update(&mut self, attr: &syn::Attribute) -> Result<()> {
        if attr.path().is_ident("tern") {
            attr.parse_nested_meta(|meta| {
                if !meta.path.is_ident("options_via") {
                    return Err(meta.error("expected `options_via`"));
                }
                self.options_via = true;
                Ok(())
            })?;
        }
        Ok(())
    }
}
