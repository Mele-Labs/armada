# Storefront web

The shop's web front: the product pages, the cart and the checkout.

## Running it

```bash
cargo run --bin web
```

The site listens on `localhost:8080`. It reads prices from the pricing service, so start that first.

## Where things are

| Folder | What it holds |
|---|---|
| `src/checkout` | The cart, its totals and the checkout page |
| `src/settings` | The account settings pages and their theme |
| `public` | Pictures and the logo |
| `docs` | How the checkout works, step by step |

## The cart

A cart is kept for **fourteen days** after the last thing was added to it. A guest's cart moves into their account
when they sign in, adding to what the account already held. See `docs/checkout.md`.

- At most 99 of one product.
- A coupon is kept in upper case.
- Shipping is free above the line the pricing service sets.

> The checkout page reads the cart once per request. If it reads it twice, the page loads twice as slowly.
