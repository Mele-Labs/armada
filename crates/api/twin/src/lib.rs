//! `#[twin]`: the object-safe twin of one of `api`'s daemon traits.
//!
//! The daemon traits return `impl Future`, so a type implements them with `async fn` and no
//! box, and no `dyn` can hold one. The router holds the daemon as a `dyn` so that every route
//! compiles once, in `api`, rather than again in each crate that names `Fleet`. This writes,
//! beside trait `T`, a trait `DynT` with the same methods returning boxed futures, and one
//! blanket impl of `DynT` for every `T`, so nothing implements a twin by hand and a twin
//! cannot drift from its trait. `docs/spikes/ci-test-compile.md`, *The router over a trait object*.

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::{format_ident, quote};
use syn::visit_mut::VisitMut;
use syn::{
    parse_macro_input, parse_quote, FnArg, GenericArgument, ItemTrait, Lifetime, PathArguments,
    ReturnType, TraitItem, Type, TypeParamBound,
};

#[proc_macro_attribute]
pub fn twin(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return syn::Error::new(Span::call_site(), "`#[twin]` takes no arguments")
            .to_compile_error()
            .into();
    }
    let source = parse_macro_input!(item as ItemTrait);
    match twinned(&source) {
        Ok(twin) => quote!(#source #twin).into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn twinned(source: &ItemTrait) -> syn::Result<proc_macro2::TokenStream> {
    let vis = &source.vis;
    let name = &source.ident;
    let twin = format_ident!("Dyn{}", name);
    let said = format!("[`{name}`] with every future boxed, so a `dyn` can hold it. Written by `#[twin]`; implemented for every [`{name}`].");
    let lifetime = Lifetime::new("'twin", Span::call_site());
    let mut declared = Vec::new();
    let mut forwarded = Vec::new();
    for item in &source.items {
        let TraitItem::Fn(method) = item else {
            return Err(syn::Error::new_spanned(item, "`#[twin]` twins methods only"));
        };
        let sig = &method.sig;
        if !sig.generics.params.is_empty() || sig.generics.where_clause.is_some() {
            return Err(syn::Error::new_spanned(&sig.generics, "a twinned method takes no generics"));
        }
        let method_name = &sig.ident;
        let mut receiver = None;
        let mut args = Vec::new();
        let mut names = Vec::new();
        for (index, input) in sig.inputs.iter().enumerate() {
            match input {
                FnArg::Receiver(taken) => receiver = Some(taken.clone()),
                FnArg::Typed(typed) => {
                    let arg = format_ident!("twin_{}", index);
                    names.push(arg.clone());
                    args.push((arg, (*typed.ty).clone()));
                }
            }
        }
        let Some(mut receiver) = receiver else {
            return Err(syn::Error::new_spanned(sig, "a twinned method takes self"));
        };
        let call = quote!(<TwinOf as #name>::#method_name(self #(, #names)*));
        match future_output(&sig.output) {
            Some(output) => {
                // Every borrow the future may hold lives as long as the box says.
                let mut naming = NameElided(lifetime.clone());
                if let Some((_, slot)) = &mut receiver.reference {
                    *slot = Some(lifetime.clone());
                }
                naming.visit_receiver_mut(&mut receiver);
                let args: Vec<_> = args
                    .into_iter()
                    .map(|(arg, mut ty)| {
                        naming.visit_type_mut(&mut ty);
                        quote!(#arg: #ty)
                    })
                    .collect();
                let boxed: Type = parse_quote!(
                    ::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = #output> + ::std::marker::Send + #lifetime>>
                );
                let head = quote!(fn #method_name<#lifetime>(#receiver #(, #args)*) -> #boxed);
                declared.push(quote!(#head;));
                forwarded.push(quote!(#head { ::std::boxed::Box::pin(#call) }));
            }
            None => {
                let output = &sig.output;
                let args = args.iter().map(|(arg, ty)| quote!(#arg: #ty));
                let head = quote!(fn #method_name(#receiver #(, #args)*) #output);
                declared.push(quote!(#head;));
                forwarded.push(quote!(#head { #call }));
            }
        }
    }
    Ok(quote! {
        #[doc = #said]
        #vis trait #twin: ::std::marker::Send + ::std::marker::Sync + 'static {
            #(#declared)*
        }

        impl<TwinOf: #name> #twin for TwinOf {
            #(#forwarded)*
        }
    })
}

/// `X` of `-> impl Future<Output = X> + Send`, or none for a method that answers at once.
fn future_output(output: &ReturnType) -> Option<Type> {
    let ReturnType::Type(_, ty) = output else { return None };
    let Type::ImplTrait(bounds) = &**ty else { return None };
    bounds.bounds.iter().find_map(|bound| {
        let TypeParamBound::Trait(bound) = bound else { return None };
        let last = bound.path.segments.last()?;
        if last.ident != "Future" {
            return None;
        }
        let PathArguments::AngleBracketed(arguments) = &last.arguments else { return None };
        arguments.args.iter().find_map(|argument| match argument {
            GenericArgument::AssocType(output) if output.ident == "Output" => Some(output.ty.clone()),
            _ => None,
        })
    })
}

/// Names every elided or `'_` borrow with the twin's one lifetime.
struct NameElided(Lifetime);

impl VisitMut for NameElided {
    fn visit_type_reference_mut(&mut self, reference: &mut syn::TypeReference) {
        if reference.lifetime.is_none() {
            reference.lifetime = Some(self.0.clone());
        }
        syn::visit_mut::visit_type_reference_mut(self, reference);
    }

    fn visit_lifetime_mut(&mut self, lifetime: &mut Lifetime) {
        if lifetime.ident == "_" {
            *lifetime = self.0.clone();
        }
    }
}
