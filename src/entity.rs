/// A handle to one lifetime of an entity slot in its originating world.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Entity {
    index: u32,
    generation: u32,
}

impl Entity {
    /// Returns the slot index, which the world can reuse after despawn.
    pub fn index(self) -> u32 {
        self.index
    }

    /// Returns the slot generation, which advances before reuse.
    pub fn generation(self) -> u32 {
        self.generation
    }
}

#[derive(Default)]
pub(crate) struct Entities {
    slots: Vec<Slot>,
    free: Vec<u32>,
}

struct Slot {
    generation: u32,
    alive: bool,
}

impl Entities {
    pub fn spawn(&mut self) -> Entity {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.alive = true;
            return Entity {
                index,
                generation: slot.generation,
            };
        }

        let index = u32::try_from(self.slots.len()).expect("entity indices exhausted");
        self.slots.push(Slot {
            generation: 0,
            alive: true,
        });
        Entity {
            index,
            generation: 0,
        }
    }

    pub fn is_alive(&self, entity: Entity) -> bool {
        self.slots
            .get(entity.index as usize)
            .is_some_and(|slot| slot.alive && slot.generation == entity.generation)
    }

    pub fn release(&mut self, entity: Entity) {
        let slot = &mut self.slots[entity.index as usize];
        slot.alive = false;
        // Retire an exhausted slot so a very old handle can never revive.
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(entity.index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_exhaustion_retires_the_slot() {
        let mut entities = Entities::default();
        let original = entities.spawn();
        entities.slots[original.index() as usize].generation = u32::MAX;
        let last = Entity {
            generation: u32::MAX,
            ..original
        };
        entities.release(last);
        let next = entities.spawn();
        assert_ne!(next.index(), original.index());
        assert!(!entities.is_alive(original));
        assert!(!entities.is_alive(last));
    }
}
