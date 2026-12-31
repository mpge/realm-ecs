//! A sparse-set entity component system. Any owned `'static` type can be a
//! component or a resource.
//!
//! ```
//! use realm_ecs::{Changed, World};
//!
//! struct Position(i32);
//! struct Velocity(i32);
//!
//! let mut world = World::new();
//! let player = world.spawn().with(Position(3)).with(Velocity(2)).id();
//! world.increment_change_tick();
//! for (_, (velocity, position)) in world.query::<(&Velocity, &mut Position)>() {
//!     position.0 += velocity.0;
//! }
//! let updates: Vec<_> = world.query_filtered::<&Position, Changed<Position>>()
//!     .map(|(entity, position)| (entity, position.0))
//!     .collect();
//! assert_eq!(updates, [(player, 5)]);
//! ```

#![deny(missing_docs, unsafe_op_in_unsafe_fn)]

mod commands;
mod entity;
mod events;
mod query;
mod resources;
mod storage;
mod world;

pub use commands::Commands;
pub use entity::Entity;
pub use events::Events;
pub use query::{Added, Changed, Or, QueryData, QueryFilter, With, Without};
pub use resources::Resources;
pub use world::{EntityBuilder, World};
