# Realm ECS

<h3 align="center">Store game entities and update matching components together in plain Rust.</h3>

<p align="center">
  <a href="#quick-start"><b>Quick start</b></a> &nbsp;·&nbsp;
  <a href="src/query.rs"><b>Query API</b></a> &nbsp;·&nbsp;
  <a href="tests/world.rs"><b>Tests</b></a>
</p>

```rust
use realm_ecs::{Changed, World};

struct Position(i32);
struct Velocity(i32);

fn main() {
    let mut world = World::new();
    let runner = world.spawn().with(Position(3)).with(Velocity(2)).id();
    world.increment_change_tick();
    for (_, (position, velocity)) in world.query::<(&mut Position, &Velocity)>() {
        position.0 += velocity.0;
    }

    let mut moved = world.query_filtered::<&Position, Changed<Position>>();
    assert_eq!(moved.next().map(|(id, p)| (id, p.0)), Some((runner, 5)));
}
```

## What is Realm ECS?

Realm ECS is a standalone Rust entity component system for games. It stores components in sparse sets and supports typed queries, change detection, shared world resources, double-buffered events, and deferred commands.

<table>
<tr>
<td width="63%" valign="middle">

### Keep handles across updates

A handle contains a slot index and a generation. Recycling a slot after despawn advances its generation, so an old handle cannot edit its new occupant. [Entity allocation](src/entity.rs)

</td>
<td width="37%" align="center">

<code>spawn → (index, generation)</code><br>
<code>despawn → reuse with new generation</code>

</td>
</tr>
<tr>
<td width="37%" align="center">

<code>increment_change_tick()</code><br>
<code>write Position</code><br>
<code>Changed&lt;Position&gt;</code>

</td>
<td width="63%" valign="middle">

### Find what moved this tick

Advance the change tick at the boundary you choose. An insert, replacement or mutable access marks that component for `Changed<T>`, even if its value compares equal. [Query filters](src/query.rs)

</td>
</tr>
<tr>
<td width="63%" valign="middle">

### Queue structural edits

Collect commands while iterating and apply them once the query borrow ends. Spawn, insert and despawn commands take effect in the order you recorded them. [Command buffer](src/commands.rs)

</td>
<td width="37%" align="center">

<code>query → Commands</code><br>
<code>world.apply(commands)</code>

</td>
</tr>
</table>

## Features

<table>
<tr>
<td width="33%" valign="top">

**Entities**

- Generational handles
- Spawn builder and liveness checks

</td>
<td width="33%" valign="top">

**Components**

- Owned, static Rust types
- Typed insert, get, remove and mutation

</td>
<td width="33%" valign="top">

**Queries**

- Shared and exclusive references
- Tuples with up to six terms

</td>
</tr>
<tr>
<td width="33%" valign="top">

**Filters**

- `With<T>` and `Without<T>`
- Per-component change ticks

</td>
<td width="33%" valign="top">

**Shared state**

- Typed resource singletons
- Double-buffered `Events<T>`

</td>
<td width="33%" valign="top">

**World updates**

- Deferred commands
- Conflicting mutable query terms rejected

</td>
</tr>
</table>

## Built with

<img src="https://img.shields.io/badge/Rust-294B46?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust">

Storage, queries and resources use the Rust standard library. The iteration benchmark uses Criterion.

## Quick start

With Rust 1.99 or newer and Cargo, add the crate to an existing Rust project.

```sh
cargo add --git https://github.com/mpge/realm-ecs realm-ecs
```

Paste the example into a binary crate’s `src/main.rs` and run `cargo run`. Add an entity with only `Position` to see how the join selects movers.

## Learn more

| Topic | Reference |
| --- | --- |
| World state | [World and components](src/world.rs) · [Events](src/events.rs) |
| Iteration | [Query implementation](src/query.rs) · [Two-component benchmark](benches/iterate.rs) |

## License

[MIT License](LICENSE), copyright © 2026 Matthew Gros.

Realm is an independent project and is not affiliated with or endorsed by Laravel Holdings Inc.
