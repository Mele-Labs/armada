//! One error for every adapter Fleet holds as a trait object. A trait object fixes its associated
//! types, and the real adapters and the fakes raise different ones, so [`Vcs`](crate::Vcs) and
//! [`WorkProduct`](crate::WorkProduct) return this. The adapter's own error stays inside it: a
//! caller that matches on a variant reaches it with [`downcast_ref`](AdapterError::downcast_ref).

use alloc::boxed::Box;
use core::fmt;

/// What an adapter could not do, with the adapter's own error inside. It reads, prints and
/// chains as that error does.
pub struct AdapterError(Box<dyn core::error::Error + Send + Sync>);

impl AdapterError {
    pub fn new<E: core::error::Error + Send + Sync + 'static>(error: E) -> Self {
        AdapterError(Box::new(error))
    }

    /// The adapter's own error, where it is an `E`.
    pub fn downcast_ref<E: core::error::Error + 'static>(&self) -> Option<&E> {
        self.0.downcast_ref()
    }
}

impl fmt::Debug for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&*self.0, f)
    }
}

impl fmt::Display for AdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&*self.0, f)
    }
}

impl core::error::Error for AdapterError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        self.0.source()
    }
}
