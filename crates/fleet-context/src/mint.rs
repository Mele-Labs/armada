//! Asking for an id rather than inventing one. `fleet::mint` has the machine's mint and says why ids are minted in one place;
//! the trait is here, below Fleet, so a subsystem can mint without taking Fleet.

use std::sync::Arc;

use core_model::Ulid;

/// A fresh id, asked for rather than invented at the call site.
///
/// **One method.** There is no `job_id()`/`drone_id()` pair, because a ULID
/// does not know what it names — the newtype it is wrapped in does, and that
/// wrapping happens where the record is made.
pub trait Mint: Send + Sync {
    fn ulid(&self) -> Ulid;
}

impl<M: Mint + ?Sized> Mint for Arc<M> {
    fn ulid(&self) -> Ulid {
        (**self).ulid()
    }
}
