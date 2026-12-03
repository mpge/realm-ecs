use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use realm_ecs::World;

struct Position(f32);
struct Velocity(f32);

fn iterate(c: &mut Criterion) {
    let mut world = World::new();
    for index in 0..10_000 {
        world
            .spawn()
            .with(Position(index as f32))
            .with(Velocity(0.5));
    }

    c.bench_function("iterate_position_velocity", |b| {
        b.iter(|| {
            for (_, (position, velocity)) in world.query::<(&mut Position, &Velocity)>() {
                position.0 += velocity.0;
                black_box(&*position);
            }
        })
    });
}

criterion_group!(benches, iterate);
criterion_main!(benches);
