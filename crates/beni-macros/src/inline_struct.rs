use crate::attr::{
    class_and_name, class_ident, derive_attribute, registered_class, reject_field_attributes,
};
use proc_macro2::TokenStream;
use quote::quote;
use syn::{spanned::Spanned, Data, DeriveInput, Error};

pub fn expand_derive(input: DeriveInput) -> Result<TokenStream, Error> {
    let attr = derive_attribute(&input, "InlineStruct")?;
    if !matches!(input.data, Data::Struct(_)) {
        return Err(Error::new(
            input.span(),
            "InlineStruct can be derived for a struct alone",
        ));
    }
    let (class, name) = class_and_name(attr)?;
    reject_field_attributes(&input.data)?;

    let ident = &input.ident;
    let registered = registered_class(class_ident("CLASS"), &class, "InlineStruct")?;
    let (decl, lazy, path) = (&registered.decl, &registered.ident, &registered.path);

    // The bound is checked where the type is declared, so a payload too
    // large fails here rather than at its first use.
    Ok(quote! {
        const _: () = ::beni::inline_struct::AssertInlineLayout::<#ident>::CHECK;

        const _: () = {
        #decl

        unsafe impl ::beni::InlineStruct for #ident {
            fn class(mrb: &::beni::Mrb) -> ::beni::RClass {
                mrb.get_inner(&#lazy)
            }

            fn inline_type() -> &'static ::beni::InlineType<Self> {
                static INLINE_TYPE: ::beni::InlineType<#ident> = ::beni::InlineType::new(#name);
                &INLINE_TYPE
            }

            fn register_classes(mrb: &::beni::Mrb) -> ::core::result::Result<(), ::beni::Error> {
                mrb.register_inline_class::<Self>(&#lazy, #path)?;
                ::core::result::Result::Ok(())
            }
        }
        };

        impl ::beni::TryConvert for #ident {
            fn try_convert(
                val: ::beni::Value,
                mrb: &::beni::Mrb,
            ) -> ::core::result::Result<Self, ::beni::Error> {
                <::beni::Inline<Self> as ::beni::TryConvert>::try_convert(val, mrb)
                    .map(::beni::Inline::get)
            }
        }

        // SAFETY: an `InlineStruct` is `bytemuck::Pod`, which no type
        // holding a `Value` is.
        unsafe impl ::beni::TryConvertOwned for #ident {}

        impl ::beni::IntoValue for #ident {
            fn into_value(self, mrb: &::beni::Mrb) -> ::beni::Value {
                ::beni::ReprValue::as_value(::beni::Inline::new(mrb, self))
            }
        }
    })
}
