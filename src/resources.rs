use std::any::{Any, TypeId};
use std::collections::HashMap;

/// A collection with at most one resource of each concrete type.
#[derive(Default)]
pub struct Resources {
    values: HashMap<TypeId, Box<dyn Any>>,
}

impl Resources {
    /// Stores a resource and returns the previous value of this type, if any.
    pub fn insert<T: 'static>(&mut self, value: T) -> Option<T> {
        self.values
            .insert(TypeId::of::<T>(), Box::new(value))
            .map(|old| *old.downcast::<T>().expect("resource type matches its key"))
    }

    /// Takes ownership of a resource, leaving its type vacant.
    pub fn remove<T: 'static>(&mut self) -> Option<T> {
        self.values.remove(&TypeId::of::<T>()).map(|value| {
            *value
                .downcast::<T>()
                .expect("resource type matches its key")
        })
    }

    /// Lazily creates a shared resource on its first use.
    pub fn get_or_insert_with<T: 'static>(&mut self, init: impl FnOnce() -> T) -> &mut T {
        self.values
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(init()))
            .downcast_mut()
            .expect("resource type matches its key")
    }

    /// Borrows the resource of this type if present.
    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.values.get(&TypeId::of::<T>())?.downcast_ref()
    }

    /// Mutably borrows the resource of this type if present.
    pub fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.values.get_mut(&TypeId::of::<T>())?.downcast_mut()
    }
}
