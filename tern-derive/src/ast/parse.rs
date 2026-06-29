use proc_macro2::Span;
use regex::Regex;
use std::ffi::OsStr;
use std::fmt::{self, Display, Formatter};
use std::fs::DirEntry;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use syn::Result;
use syn::spanned::Spanned;

const PAT: &str = r#"^(V|U|D)(\d+)__(\w+)\.(sql|rs)$"#;

fn filename_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(PAT).unwrap())
}

pub(crate) struct SourceFile {
    pub(crate) path: syn::LitStr,
    pub(crate) version: i64,
    pub(crate) description: syn::LitStr,
    pub(crate) module: syn::Ident,
    pub(crate) ext: Extension,
    pub(crate) typ: MigrationType,
}

impl SourceFile {
    pub(crate) fn from_spanned<S: Spanned>(val: &S) -> Result<Self> {
        let span = val.span();
        let path = span.local_file().ok_or_else(|| {
            syn::Error::new(span, "failed to resolve source file")
        })?;
        Self::from_path(&path)
    }

    pub(crate) fn from_source_dir(
        source: &syn::LitStr,
    ) -> Result<impl Iterator<Item = Result<Self>>> {
        let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
            .expect("CARGO_MANIFEST_DIR unset");
        let dir = PathBuf::from(manifest_dir).join(source.value());
        Self::from_dir(&dir, source.span())
    }

    pub(crate) fn from_call_site() -> Result<impl Iterator<Item = Result<Self>>>
    {
        let span = Span::call_site();
        let file = span.local_file().ok_or_else(|| {
            syn::Error::new(span, "failed to resolve source file")
        })?;
        let file = std::path::absolute(file)
            .map_err(|e| syn::Error::new(span, e.to_string()))?;
        let dir = if file.ends_with("mod.rs") {
            file.with_file_name("")
        } else {
            file.with_extension("")
        };
        Self::from_dir(&dir, span)
    }

    fn from_dir(
        dir: &Path,
        span: Span,
    ) -> Result<impl Iterator<Item = Result<Self>> + use<>> {
        let iter = dir_entries(dir, span)?
            .map(|res| res.and_then(|entry| Self::from_path(&entry.path())));
        Ok(iter)
    }

    pub(crate) fn from_path(path: &Path) -> Result<Self> {
        source_file(path)
    }

    pub(crate) fn is_simple(&self) -> bool {
        matches!(self.typ, MigrationType::Simple)
    }

    pub(crate) fn is_pair(&self, other: &Self) -> bool {
        !self.is_simple()
            && !other.is_simple()
            && self.description.value() == other.description.value()
            && self.version == other.version
            && self.typ != other.typ
    }
}

fn dir_entries(
    path: &Path,
    span: Span,
) -> Result<Box<dyn Iterator<Item = Result<DirEntry>>>> {
    let source_dir = std::fs::read_dir(path).map_err(|e| {
        syn::Error::new(
            span,
            format!(
                "error reading source dir from {}: {e}",
                path.as_os_str().display(),
            ),
        )
    })?;
    let iter = source_dir.filter_map(move |entry| {
        match entry.map_err(|e| {
            syn::Error::new(span, format!("error with source entry: {e}"))
        }) {
            Err(e) => Some(Err(e)),
            Ok(val)
                if val.file_name().to_str().is_some_and(|f| {
                    !(f == "mod.rs" || f.starts_with("."))
                }) =>
            {
                Some(Ok(val))
            },
            _ => None,
        }
    });
    Ok(Box::new(iter))
}

fn source_file(path: &Path) -> Result<SourceFile> {
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or_else(|| syn::Error::new(Span::call_site(), "invalid path"))?;

    let re = filename_re();

    let capt = re.captures(file_name).ok_or_else(|| {
        syn::Error::new(
            Span::call_site(),
            format!("invalid name: expected {PAT}"),
        )
    })?;

    let version = capt
        .get(2)
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .ok_or_else(|| syn::Error::new(Span::call_site(), "invalid version"))?;

    let description = capt
        .get(3)
        .map(|d| syn::LitStr::new(d.as_str(), Span::call_site()))
        .ok_or_else(|| {
            syn::Error::new(Span::call_site(), "invalid description")
        })?;

    let ext = capt.get(4).and_then(|m| Extension::new(m.as_str())).ok_or_else(
        || syn::Error::new(Span::call_site(), "invalid extension"),
    )?;

    let typ =
        capt.get(1).and_then(|m| MigrationType::new(m.as_str())).ok_or_else(
            || syn::Error::new(Span::call_site(), "invalid source type"),
        )?;

    let module = path
        .file_stem()
        .and_then(OsStr::to_str)
        .map(|s| syn::Ident::new(&s.to_lowercase(), Span::call_site()))
        .ok_or_else(|| {
            syn::Error::new(
                Span::call_site(),
                format!("{typ}{version} filename invalid"),
            )
        })?;

    let pstr = path.to_string_lossy().to_string();
    let path = syn::LitStr::new(&pstr, module.span());

    Ok(SourceFile { path, version, description, module, ext, typ })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extension {
    Rs,
    Sql,
}

impl Extension {
    fn new(ext: &str) -> Option<Self> {
        Some(match ext {
            "rs" => Self::Rs,
            "sql" => Self::Sql,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MigrationType {
    Up,
    Down,
    #[default]
    Simple,
}

impl MigrationType {
    fn new(capt: &str) -> Option<Self> {
        Some(match capt {
            "U" => Self::Up,
            "D" => Self::Down,
            "V" => Self::Simple,
            _ => return None,
        })
    }
}

impl Display for MigrationType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Up => "U",
            Self::Down => "D",
            Self::Simple => "V",
        };
        f.write_str(s)
    }
}
