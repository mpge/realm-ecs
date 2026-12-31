use std::any::Any;
use std::cell::{Cell, UnsafeCell};

use crate::Entity;

pub(crate) trait ErasedStorage: Any {
    fn erase(&mut self, entity: Entity);
}

pub(crate) struct SparseSet<T> {
    sparse: Vec<usize>,
    pub(crate) entities: Vec<Entity>,
    entries: Vec<Entry<T>>,
}

// Iterators can hold references to several distinct rows at once. The query
// code borrows the index and change metadata independently of each value.
pub struct Entry<T> {
    pub(crate) value: UnsafeCell<T>,
    pub(crate) added: u64,
    pub(crate) changed: Cell<u64>,
}

impl<T> Default for SparseSet<T> {
    fn default() -> Self {
        Self {
            sparse: Vec::new(),
            entities: Vec::new(),
            entries: Vec::new(),
        }
    }
}

impl<T> SparseSet<T> {
    fn dense_index(&self, entity: Entity) -> Option<usize> {
        let index = *self.sparse.get(entity.index() as usize)?;
        (self.entities.get(index) == Some(&entity)).then_some(index)
    }

    pub fn entry(&self, entity: Entity) -> Option<&Entry<T>> {
        self.dense_index(entity).map(|i| &self.entries[i])
    }

    pub fn entry_mut(&mut self, entity: Entity) -> Option<&mut Entry<T>> {
        self.dense_index(entity).map(|i| &mut self.entries[i])
    }

    pub fn insert(&mut self, entity: Entity, value: T, tick: u64) {
        if let Some(existing) = self.entry_mut(entity) {
            *existing.value.get_mut() = value;
            existing.changed.set(tick);
            return;
        }
        let entry = Entry {
            value: UnsafeCell::new(value),
            added: tick,
            changed: Cell::new(tick),
        };
        let slot = entity.index() as usize;
        if slot >= self.sparse.len() {
            self.sparse.resize(slot + 1, usize::MAX);
        }
        self.sparse[slot] = self.entries.len();
        self.entities.push(entity);
        self.entries.push(entry);
    }

    pub fn remove(&mut self, entity: Entity) -> Option<T> {
        let index = self.dense_index(entity)?;
        self.entities.swap_remove(index);
        self.sparse[entity.index() as usize] = usize::MAX;
        if let Some(moved) = self.entities.get(index) {
            self.sparse[moved.index() as usize] = index;
        }
        Some(self.entries.swap_remove(index).value.into_inner())
    }
}

impl<T: 'static> ErasedStorage for SparseSet<T> {
    fn erase(&mut self, entity: Entity) {
        self.remove(entity);
    }
}
