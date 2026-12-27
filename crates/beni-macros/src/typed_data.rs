use crate::attr::{
    beni_attribute, class_ident, derive_attribute, registered_class, reject_field_attributes,
    typed_data_attribute, variant_class, RegisteredClass, TypeAttribute,
};
use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::{Data, DeriveInput, Error, Meta, Token};

pub fn expand_wrap(attrs: TokenStream, item: TokenStream) -> TokenStream {
    let (derive, attrs) = match inline_requested(attrs.clone()) {
        Some(rest) => (quote!(::beni::InlineStruct), rest),
        None => (quote!(::beni::TypedData), attrs),
    };
    quote! {
        #[derive(#derive)]
        #[beni(#attrs)]
        #item
    }
}

/// The arguments left once a bare `inline` is taken out of them, and
/// nothing when `inline` is absent. Arguments that do not parse go on
/// to the derive untouched, which reports them.
fn inline_requested(attrs: TokenStream) -> Option<TokenStream> {
    let parser = Punctuated::<Meta, Token![,]>::parse_terminated;
    let metas = parser.parse2(attrs).ok()?;
    let (inline, rest): (Vec<_>, Vec<_>) = metas
        .into_iter()
        .partition(|meta| matches!(meta, Meta::Path(path) if path.is_ident("inline")));
    if inline.is_empty() {
        return None;
    }
    Some(quote!(#(#rest),*))
}

pub fn expand_derive(input: DeriveInput) -> Result<TokenStream, Error> {
    let attr = derive_attribute(&input, "TypedData")?;

    let TypeAttribute {
        class,
        name,
        free_immediately,
    } = typed_data_attribute(attr)?;
    let free_immediately = free_immediately.then(|| quote!(.free_immediately()));

    let ident = &input.ident;
    let own = registered_class(class_ident("CLASS"), &class, "TypedData")?;
    let variants = variant_classes(&input.data)?;
    let class_for = class_for(&variants, variant_count(&input.data));
    reject_field_attributes(&input.data)?;

    let own_ident = &own.ident;
    let classes = core::iter::once(&own).chain(variants.iter().map(|(_, class)| class));
    let decls = classes.clone().map(|class| &class.decl);
    let registrations = classes.map(|RegisteredClass { ident, path, .. }| {
        quote! { mrb.register_class(&#ident, #path)?; }
    });

    // Every class the implementation names is made a data class as it
    // registers, which is the contract `unsafe impl TypedData` asks of it.
    Ok(quote! {
        const _: () = {
            #(#decls)*

            unsafe impl ::beni::TypedData for #ident {
                fn class(mrb: &::beni::Mrb) -> ::beni::RClass {
                    mrb.get_inner(&#own_ident)
                }

                fn data_type() -> &'static ::beni::DataType<Self> {
                    static DATA_TYPE: ::beni::DataType<#ident> =
                        ::beni::DataType::new(#name)#free_immediately;
                    &DATA_TYPE
                }

                fn register_classes(mrb: &::beni::Mrb) -> ::core::result::Result<(), ::beni::Error> {
                    #(#registrations)*
                    ::core::result::Result::Ok(())
                }

                #class_for
            }
        };
    })
}

/// The class of each enum variant carrying `#[beni(class = "...")]`,
/// beside the variant it names.
fn variant_classes(data: &Data) -> Result<Vec<(&syn::Ident, RegisteredClass)>, Error> {
    let Data::Enum(data) = data else {
        return Ok(Vec::new());
    };
    let mut classes = Vec::new();
    for (index, variant) in data.variants.iter().enumerate() {
        if let Some(attr) = beni_attribute(&variant.attrs)? {
            let path = variant_class(attr)?;
            let ident = class_ident(&format!("VARIANT_{index}"));
            classes.push((&variant.ident, registered_class(ident, &path, "TypedData")?));
        }
    }
    Ok(classes)
}

/// `class_for` returning each variant's own class, for an enum whose
/// variants carry `#[beni(class = "...")]`; nothing otherwise. A variant
/// without a class of its own returns the type's class.
fn class_for(variants: &[(&syn::Ident, RegisteredClass)], count: usize) -> TokenStream {
    if variants.is_empty() {
        return TokenStream::new();
    }
    let arms = variants.iter().map(|(variant, class)| {
        let lazy = &class.ident;
        quote! { Self::#variant { .. } => mrb.get_inner(&#lazy) }
    });
    let rest =
        (variants.len() < count).then(|| quote! { _ => <Self as ::beni::TypedData>::class(mrb), });
    quote! {
        fn class_for(mrb: &::beni::Mrb, value: &Self) -> ::beni::RClass {
            match value {
                #(#arms,)*
                #rest
            }
        }
    }
}

/// How many variants an enum declares; none for any other type.
fn variant_count(data: &Data) -> usize {
    match data {
        Data::Enum(data) => data.variants.len(),
        _ => 0,
    }
}
