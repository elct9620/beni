//! The `#[beni(...)]` attribute reading both derives share.

use proc_macro2::{Ident, Literal, Span, TokenStream};
use quote::{quote, ToTokens};
use std::ffi::CString;
use syn::{spanned::Spanned, Attribute, Data, DeriveInput, Error, Field, LitStr};

/// The type-level `#[beni]` attribute a derive of `trait_name` reads,
/// for a type declaring no generic parameters or lifetimes.
pub fn derive_attribute<'a>(
    input: &'a DeriveInput,
    trait_name: &str,
) -> Result<&'a Attribute, Error> {
    let attr = beni_attribute(&input.attrs)?
        .ok_or_else(|| Error::new(input.span(), "missing #[beni(class = \"...\")] attribute"))?;
    if !input.generics.to_token_stream().is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            format!(
                "{trait_name} cannot be derived for a type with generic parameters or lifetimes"
            ),
        ));
    }
    Ok(attr)
}

/// The `class` and `name` a type-level `#[beni]` attribute gives, `name`
/// defaulting to `class`, as the C string the descriptor carries.
pub fn class_and_name(attr: &Attribute) -> Result<(LitStr, Literal), Error> {
    let attr = type_attribute(attr, &["class", "name"])?;
    Ok((attr.class, attr.name))
}

/// What a type-level `#[beni]` attribute gives.
pub struct TypeAttribute {
    pub class: LitStr,
    pub name: Literal,
    pub free_immediately: bool,
}

/// The type-level attribute of a wrapped type.
pub fn typed_data_attribute(attr: &Attribute) -> Result<TypeAttribute, Error> {
    type_attribute(attr, &["class", "name", "free_immediately"])
}

/// The `class` an enum variant's `#[beni]` attribute names.
pub fn variant_class(attr: &Attribute) -> Result<LitStr, Error> {
    type_attribute(attr, &["class"]).map(|attr| attr.class)
}

/// What `attr` gives, each argument one `accepted` names.
fn type_attribute(attr: &Attribute, accepted: &[&str]) -> Result<TypeAttribute, Error> {
    let mut class = None;
    let mut name = None;
    let mut free_immediately = false;
    attr.parse_nested_meta(|meta| {
        if !accepted.iter().any(|known| meta.path.is_ident(known)) {
            return Err(unsupported(&meta, accepted));
        }
        if meta.path.is_ident("free_immediately") {
            free_immediately = true;
            return Ok(());
        }
        let value = Some(nul_free(meta.value()?.parse()?)?);
        if meta.path.is_ident("class") {
            class = value;
        } else {
            name = value;
        }
        Ok(())
    })?;
    let class = class.ok_or_else(|| Error::new(attr.span(), "missing attribute: `class = ...`"))?;
    let name = name.unwrap_or_else(|| class.clone());
    let name = Literal::c_string(&CString::new(name.value()).expect("checked NUL-free"));
    Ok(TypeAttribute {
        class,
        name,
        free_immediately,
    })
}

/// The identifier of a registered class's static.
pub fn class_ident(name: &str) -> Ident {
    Ident::new(name, Span::call_site())
}

/// A class an expansion names: the `Lazy` static `ident` holding, in each
/// interpreter, the class `path` resolved to when it was registered. Read
/// before then, it panics naming the `register_classes` call that registers
/// it. Nothing resolves on a read, so what a Ruby program binds over it
/// reaches no wrap.
pub struct RegisteredClass {
    pub ident: Ident,
    pub path: Literal,
    pub decl: TokenStream,
}

pub fn registered_class(
    ident: Ident,
    path: &LitStr,
    trait_name: &str,
) -> Result<RegisteredClass, Error> {
    let literal = class_path(path)?;
    let unregistered = unregistered(path, trait_name);
    let decl = quote! {
        static #ident: ::beni::value::Lazy<::beni::RClass> =
            ::beni::value::Lazy::new(|_| #unregistered);
    };
    Ok(RegisteredClass {
        ident,
        path: literal,
        decl,
    })
}

/// The panic naming the `register_classes` call that registers `path`.
pub fn unregistered(path: &LitStr, trait_name: &str) -> TokenStream {
    let text = path.value();
    let message = format!(
        "{{}} is not registered with this interpreter; \
         call <Self as ::beni::{trait_name}>::register_classes while the gem installs"
    );
    quote! { ::core::panic!(#message, #text) }
}

/// A class path as the C string a registration resolves, rejecting a
/// path holding a segment no constant fetch could resolve.
pub fn class_path(path: &LitStr) -> Result<Literal, Error> {
    let text = path.value();
    if text.split("::").any(str::is_empty) {
        return Err(Error::new(path.span(), "class path holds an empty segment"));
    }
    Ok(Literal::c_string(
        &CString::new(text).expect("checked NUL-free"),
    ))
}

/// A field takes no `#[beni]` attribute.
pub fn reject_field_attributes(data: &Data) -> Result<(), Error> {
    let mut fields: Box<dyn Iterator<Item = &Field>> = match data {
        Data::Struct(data) => Box::new(data.fields.iter()),
        Data::Enum(data) => Box::new(data.variants.iter().flat_map(|v| v.fields.iter())),
        Data::Union(data) => Box::new(data.fields.named.iter()),
    };
    match fields.find_map(|field| field.attrs.iter().find(|a| a.path().is_ident("beni"))) {
        Some(attr) => Err(Error::new(attr.span(), "unsupported attribute on a field")),
        None => Ok(()),
    }
}

pub fn beni_attribute(attrs: &[Attribute]) -> Result<Option<&Attribute>, Error> {
    let mut found = attrs.iter().filter(|attr| attr.path().is_ident("beni"));
    let first = found.next();
    if let Some(duplicate) = found.next() {
        return Err(Error::new(duplicate.span(), "duplicate #[beni] attribute"));
    }
    Ok(first)
}

fn nul_free(lit: LitStr) -> Result<LitStr, Error> {
    if lit.value().contains('\0') {
        return Err(Error::new(lit.span(), "must not contain a NUL byte"));
    }
    Ok(lit)
}

/// An attribute the macros do not accept: mruby's data type carries a
/// name and a release hook and nothing else to configure.
fn unsupported(meta: &syn::meta::ParseNestedMeta, accepted: &[&str]) -> Error {
    let name = meta.path.to_token_stream().to_string();
    let accepted = accepted.join("`, `");
    meta.error(format!(
        "unsupported attribute `{name}`; accepted here: `{accepted}`"
    ))
}
