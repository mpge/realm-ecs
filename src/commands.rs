use crate::{Entity, EntityBuilder, World};

type Command = Box<dyn FnOnce(&mut World)>;

/// Structural changes queued during iteration and applied in insertion order.
///
/// ```
/// use realm_ecs::{Commands, World};
///
/// let mut world = World::new();
/// let mut commands = Commands::new();
/// commands.spawn(|entity| { entity.with(10_u32); });
/// world.apply(commands);
/// assert_eq!(world.query::<&u32>().count(), 1);
/// ```
#[derive(Default)]
pub struct Commands {
    queue: Vec<Command>,
}

impl Commands {
    /// Creates an empty command buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves another system's queued changes to the end of this buffer.
    /// Both the buffers' internal order and the caller's merge order are kept.
    pub fn append(&mut self, other: &mut Self) {
        self.queue.append(&mut other.queue);
    }

    /// Queues a new entity. The closure receives its builder during application.
    pub fn spawn(&mut self, build: impl FnOnce(EntityBuilder<'_>) + 'static) {
        self.queue.push(Box::new(move |world| build(world.spawn())));
    }

    /// Queues a despawn. A handle that is stale at application time is ignored.
    pub fn despawn(&mut self, entity: Entity) {
        self.queue.push(Box::new(move |world| {
            world.despawn(entity);
        }));
    }

    /// Removes a component when the buffer is applied. Missing components and
    /// despawned entities are ignored, even if the entity index has been reused.
    pub fn remove<T: 'static>(&mut self, entity: Entity) {
        self.queue.push(Box::new(move |world| {
            world.remove::<T>(entity);
        }));
    }

    /// Queues an insertion or replacement for an entity still alive at application time.
    pub fn insert<T: 'static>(&mut self, entity: Entity, value: T) {
        self.queue.push(Box::new(move |world| {
            world.insert(entity, value);
        }));
    }
}

impl World {
    /// Executes all queued commands, consuming the buffer.
    pub fn apply(&mut self, commands: Commands) {
        for command in commands.queue {
            command(self);
        }
    }
}
