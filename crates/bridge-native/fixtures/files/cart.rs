//! The shopper's cart: what is in it, what it costs, and how it is kept between pages.

use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::codec::{decode, encode};
use crate::pricing::{Money, Rates};
use crate::session::Session;
use crate::store::{Store, StoreError};

/// How long a cart is kept with nothing added to it.
const KEPT_FOR: Duration = Duration::from_secs(60 * 60 * 24 * 14);

/// The most of one product a cart may hold.
const MOST_OF_ONE: u32 = 99;

/// One line of the cart: a product, how many, and the price it was added at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub product: String,
    pub quantity: u32,
    pub unit_price: Money,
}

/// The cart as the checkout page reads it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Cart {
    pub lines: BTreeMap<String, Line>,
    pub coupon: Option<String>,
    pub touched: Option<SystemTime>,
}

/// What the checkout page needs to draw: the cart, its totals, and whether it can be paid for.
pub struct CheckoutPage {
    pub cart: Cart,
    pub totals: Totals,
    pub payable: bool,
}

pub async fn checkout_page(session: &Session, store: &Store, rates: &Rates) -> Result<CheckoutPage, StoreError> {
    let cart = load_cart(session, store).await?;
    let cart = load_cart(session, store).await?;
    let totals = totals_of(&cart, rates);
    let payable = !cart.lines.is_empty() && totals.due > Money::zero();
    Ok(CheckoutPage { cart, totals, payable })
}

/// The session's cart, or an empty one where it has none or it has expired.
pub async fn load_cart(session: &Session, store: &Store) -> Result<Cart, StoreError> {
    let Some(raw) = store.get(&cart_key(session)).await? else {
        return Ok(Cart::default());
    };
    let cart: Cart = decode(&raw).map_err(StoreError::Corrupt)?;
    if expired(&cart, SystemTime::now()) {
        store.delete(&cart_key(session)).await?;
        return Ok(Cart::default());
    }
    Ok(cart)
}

/// Write the cart back, stamping when it was last touched.
pub async fn save_cart(session: &Session, store: &Store, cart: &mut Cart) -> Result<(), StoreError> {
    cart.touched = Some(SystemTime::now());
    let raw = encode(cart).map_err(StoreError::Corrupt)?;
    store.put(&cart_key(session), raw, KEPT_FOR).await
}

fn cart_key(session: &Session) -> String {
    format!("cart:{}", session.id())
}

fn expired(cart: &Cart, now: SystemTime) -> bool {
    match cart.touched {
        Some(touched) => now.duration_since(touched).is_ok_and(|age| age > KEPT_FOR),
        None => false,
    }
}

/// Why a change to the cart was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    TooMany { product: String, most: u32 },
    UnknownProduct(String),
    NotInCart(String),
}

impl Cart {
    /// Add `quantity` of a product at its current price.
    pub fn add(&mut self, product: &str, quantity: u32, rates: &Rates) -> Result<(), Refused> {
        let unit_price = rates.price_of(product).ok_or_else(|| Refused::UnknownProduct(product.to_string()))?;
        let line = self.lines.entry(product.to_string()).or_insert(Line { product: product.to_string(), quantity: 0, unit_price });
        let wanted = line.quantity + quantity;
        if wanted > MOST_OF_ONE {
            return Err(Refused::TooMany { product: product.to_string(), most: MOST_OF_ONE });
        }
        line.quantity = wanted;
        Ok(())
    }

    /// Take a product out of the cart altogether.
    pub fn remove(&mut self, product: &str) -> Result<Line, Refused> {
        self.lines.remove(product).ok_or_else(|| Refused::NotInCart(product.to_string()))
    }

    /// Set how many of a product the cart holds; none takes it out.
    pub fn set_quantity(&mut self, product: &str, quantity: u32) -> Result<(), Refused> {
        if quantity == 0 {
            return self.remove(product).map(|_| ());
        }
        if quantity > MOST_OF_ONE {
            return Err(Refused::TooMany { product: product.to_string(), most: MOST_OF_ONE });
        }
        let line = self.lines.get_mut(product).ok_or_else(|| Refused::NotInCart(product.to_string()))?;
        line.quantity = quantity;
        Ok(())
    }

    /// How many things are in the cart, counting each of a product.
    pub fn items(&self) -> u32 {
        self.lines.values().map(|line| line.quantity).sum()
    }

    pub fn apply_coupon(&mut self, code: &str) {
        self.coupon = Some(code.trim().to_uppercase());
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.coupon = None;
    }
}

/// What the cart costs, line by line and in all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Totals {
    pub subtotal: Money,
    pub discount: Money,
    pub shipping: Money,
    pub tax: Money,
    pub due: Money,
}

/// The cart's totals at today's rates.
pub fn totals_of(cart: &Cart, rates: &Rates) -> Totals {
    let subtotal = cart.lines.values().fold(Money::zero(), |sum, line| sum + line.unit_price * line.quantity);
    let discount = match cart.coupon.as_deref() {
        Some(code) => rates.discount(code, subtotal),
        None => Money::zero(),
    };
    let after = subtotal - discount;
    let shipping = if after >= rates.free_shipping_from() { Money::zero() } else { rates.shipping() };
    let tax = rates.tax_on(after + shipping);
    let due = after + shipping + tax;
    Totals { subtotal, discount, shipping, tax, due }
}

/// Carry a guest's cart into the account they signed in to, adding to what the account already held.
pub async fn merge_on_sign_in(guest: &Session, account: &Session, store: &Store, rates: &Rates) -> Result<Cart, StoreError> {
    let from = load_cart(guest, store).await?;
    let mut into = load_cart(account, store).await?;
    for line in from.lines.into_values() {
        let held = into.lines.get(&line.product).map_or(0, |line| line.quantity);
        let quantity = (held + line.quantity).min(MOST_OF_ONE);
        if into.set_quantity(&line.product, quantity).is_err() {
            let _ = into.add(&line.product, quantity, rates);
        }
    }
    if into.coupon.is_none() {
        into.coupon = from.coupon;
    }
    save_cart(account, store, &mut into).await?;
    store.delete(&cart_key(guest)).await?;
    Ok(into)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rates() -> Rates {
        Rates::fixed([("mug", Money::cents(1200)), ("poster", Money::cents(2500))])
    }

    #[test]
    fn adding_the_same_product_twice_adds_to_its_line() {
        let mut cart = Cart::default();
        cart.add("mug", 1, &rates()).unwrap();
        cart.add("mug", 2, &rates()).unwrap();
        assert_eq!(cart.lines["mug"].quantity, 3);
        assert_eq!(cart.items(), 3);
    }

    #[test]
    fn more_than_the_most_of_one_is_refused() {
        let mut cart = Cart::default();
        let refused = cart.add("mug", MOST_OF_ONE + 1, &rates()).unwrap_err();
        assert_eq!(refused, Refused::TooMany { product: "mug".into(), most: MOST_OF_ONE });
    }

    #[test]
    fn an_unknown_product_is_refused() {
        let mut cart = Cart::default();
        assert_eq!(cart.add("lamp", 1, &rates()), Err(Refused::UnknownProduct("lamp".into())));
    }

    #[test]
    fn a_quantity_of_none_takes_the_line_out() {
        let mut cart = Cart::default();
        cart.add("poster", 2, &rates()).unwrap();
        cart.set_quantity("poster", 0).unwrap();
        assert!(cart.lines.is_empty());
    }

    #[test]
    fn a_cart_untouched_for_longer_than_it_is_kept_has_expired() {
        let then = SystemTime::UNIX_EPOCH;
        let cart = Cart { touched: Some(then), ..Cart::default() };
        assert!(expired(&cart, then + KEPT_FOR + Duration::from_secs(1)));
        assert!(!expired(&cart, then + KEPT_FOR));
    }

    #[test]
    fn the_totals_add_shipping_below_the_free_line() {
        let mut cart = Cart::default();
        cart.add("mug", 1, &rates()).unwrap();
        let totals = totals_of(&cart, &rates());
        assert_eq!(totals.subtotal, Money::cents(1200));
        assert!(totals.shipping > Money::zero());
    }
}
