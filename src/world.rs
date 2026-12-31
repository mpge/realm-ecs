use std::any::{Any, TypeId};
use std::collections::HashMap;

use crate::entity::Entities;
use crate::storage::{ErasedStorage, SparseSet};
use crate::{Entity, Resources};

/// Owns entity lifetimes, component storage and typed resources.
#[derive(Default)]
pub struct World {
    entities: Entities,
    stores: HashMap<TypeId, Box<dyn ErasedStorage>>,
    tick: u64,
    /// Singletons associated with this world.
    pub resources: Resources,
}

impl World {
    /// Creates an empty world at change tick zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Spawns a live entity immediately and returns a builder for its components.
    pub fn spawn(&mut self) -> EntityBuilder<'_> {
        let entity = self.entities.spawn();
        EntityBuilder {
            world: self,
            entity,
        }
    }

    /// Returns whether this entity's slot and generation are live in this world.
    pub fn is_alive(&self, entity: Entity) -> bool {
        self.entities.is_alive(entity)
    }

    /// Removes a live entity and drops all its components. Returns whether it was alive.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        for store in self.stores.values_mut() {
            store.erase(entity);
        }
        self.entities.release(entity);
        true
    }

    pub(crate) fn store<T: 'static>(&self) -> Option<&SparseSet<T>> {
        let erased: &dyn Any = self.stores.get(&TypeId::of::<T>())?.as_ref();
        erased.downcast_ref()
    }

    fn store_mut<T: 'static>(&mut self) -> Option<&mut SparseSet<T>> {
        let erased: &mut dyn Any = self.stores.get_mut(&TypeId::of::<T>())?.as_mut();
        erased.downcast_mut()
    }

    /// Adds or replaces a component and marks it changed. Returns false for a stale entity.
    pub fn insert<T: 'static>(&mut self, entity: Entity, value: T) -> bool {
        if !self.is_alive(entity) {
            return false;
        }
        let store: &mut dyn Any = self
            .stores
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(SparseSet::<T>::default()))
            .as_mut();
        store
            .downcast_mut::<SparseSet<T>>()
            .expect("component type matches its key")
            .insert(entity, value, self.tick);
        true
    }

    /// Removes and returns the component if this entity owns one.
    pub fn remove<T: 'static>(&mut self, entity: Entity) -> Option<T> {
        self.store_mut::<T>()?.remove(entity)
    }

    /// Borrows the component if this entity owns one.
    pub fn get<T: 'static>(&self, entity: Entity) -> Option<&T> {
        let entry = self.store::<T>()?.entry(entity)?;
        // SAFETY: The shared world borrow excludes all mutation through its public
        // API, including queries, which borrow the world exclusively.
        Some(unsafe { &*entry.value.get() })
    }

    /// Mutably borrows a component and marks it changed in the current tick.
    pub fn get_mut<T: 'static>(&mut self, entity: Entity) -> Option<&mut T> {
        let tick = self.tick;
        let entry = self.store_mut::<T>()?.entry_mut(entity)?;
        entry.changed.set(tick);
        Some(entry.value.get_mut())
    }

    /// Returns the tick used by [`Changed`](crate::Changed).
    pub fn change_tick(&self) -> u64 {
        self.tick
    }

    /// Starts a new change-detection interval.
    ///
    /// # Panics
    ///
    /// Panics if the current tick is already [`u64::MAX`].
    pub fn increment_change_tick(&mut self) {
        self.tick = self.tick.checked_add(1).expect("change ticks exhausted");
    }

    /// Stores a singleton and returns the previous value of this type, if any.
    pub fn insert_resource<T: 'static>(&mut self, value: T) -> Option<T> {
        self.resources.insert(value)
    }

    /// Takes a singleton out of the world, for example during scene teardown.
    pub fn remove_resource<T: 'static>(&mut self) -> Option<T> {
        self.resources.remove()
    }

    /// Initializes a singleton once, without replacing another system’s value.
    pub fn resource_or_insert_with<T: 'static>(&mut self, init: impl FnOnce() -> T) -> &mut T {
        self.resources.get_or_insert_with(init)
    }

    /// Borrows the resource of this type if present.
    pub fn resource<T: 'static>(&self) -> Option<&T> {
        self.resources.get()
    }

    /// Mutably borrows the resource of this type if present.
    pub fn resource_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.resources.get_mut()
    }
}

/// Configures an entity created by [`World::spawn`].
pub struct EntityBuilder<'w> {
    world: &'w mut World,
    entity: Entity,
}

impl EntityBuilder<'_> {
    /// Adds or replaces a component and returns the builder for chaining.
    pub fn with<T: 'static>(self, value: T) -> Self {
        self.world.insert(self.entity, value);
        self
    }

    /// Returns the entity handle.
    pub fn id(&self) -> Entity {
        self.entity
    }
}
