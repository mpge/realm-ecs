use std::cell::Cell;
use std::rc::Rc;

use realm_ecs::{Changed, Commands, Events, With, Without, World};

#[derive(Debug, PartialEq)]
struct Position(i32);
#[derive(Debug, PartialEq)]
struct Velocity(i32);
struct Active;
struct Paused;

#[test]
fn entity_crud_and_generation_reuse() {
    let mut world = World::new();
    let first = world.spawn().id();
    assert!(world.is_alive(first));
    assert_eq!(world.get::<Position>(first), None);
    assert!(world.insert(first, Position(4)));
    assert!(world.insert(first, Position(5)));
    world.get_mut::<Position>(first).unwrap().0 += 1;
    assert_eq!(world.remove::<Position>(first), Some(Position(6)));
    assert_eq!(world.remove::<Position>(first), None);
    assert!(world.insert(first, Active));
    assert!(world.despawn(first));
    assert!(!world.despawn(first));

    let next = world.spawn().with(Position(7)).id();
    assert_eq!(first.index(), next.index());
    assert_ne!(first.generation(), next.generation());
    assert!(!world.is_alive(first));
    assert!(!world.insert(first, Paused));
    assert!(world.get::<Position>(first).is_none());
    assert!(world.get_mut::<Position>(first).is_none());
    assert!(world.remove::<Position>(first).is_none());
    assert!(!world.despawn(first));
    assert!(world.is_alive(next));
    assert_eq!(world.get(next), Some(&Position(7)));
    assert!(world.get::<Active>(next).is_none());
}

#[test]
fn sparse_swap_removal_preserves_other_entities_values_and_ticks() {
    let mut world = World::new();
    let empty = world.spawn().id();
    let first = world.spawn().with(Position(10)).id();
    let middle = world.spawn().with(Position(20)).id();
    let last = world.spawn().with(Position(30)).id();
    world.increment_change_tick();
    world.get_mut::<Position>(last).unwrap().0 += 1;
    assert_eq!(world.remove::<Position>(middle), Some(Position(20)));
    assert!(world.despawn(first));
    assert_eq!(world.get::<Position>(empty), None);
    assert_eq!(world.get(last), Some(&Position(31)));
    assert_eq!(
        world
            .query_filtered::<&Position, Changed<Position>>()
            .collect::<Vec<_>>(),
        [(last, &Position(31))]
    );
    assert!(world.insert(middle, Position(21)));
    assert_eq!(world.remove::<Position>(last), Some(Position(31)));
    assert_eq!(world.get(middle), Some(&Position(21)));
}

#[test]
fn components_drop_once_on_replace_remove_despawn_and_world_drop() {
    struct Tracked(Rc<Cell<usize>>);
    impl Drop for Tracked {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    let drops = Rc::new(Cell::new(0));
    let mut world = World::new();
    let entity = world.spawn().with(Tracked(drops.clone())).id();
    world.insert(entity, Tracked(drops.clone()));
    assert_eq!(drops.get(), 1);
    let removed = world.remove::<Tracked>(entity).unwrap();
    assert_eq!(drops.get(), 1);
    drop(removed);
    world.insert(entity, Tracked(drops.clone()));
    world.despawn(entity);
    assert_eq!(drops.get(), 3);
    world.spawn().with(Tracked(drops.clone()));
    drop(world);
    assert_eq!(drops.get(), 4);
}

#[test]
fn joins_by_entity_and_allows_retaining_multiple_mutable_rows() {
    let mut world = World::new();
    let first = world.spawn().with(Position(3)).id();
    let only_position = world.spawn().with(Position(5)).id();
    let second = world.spawn().with(Position(7)).id();
    world.spawn().with(Velocity(100));
    world.insert(second, Velocity(2));
    world.insert(first, Velocity(1));

    let mut rows: Vec<_> = world.query::<(&mut Velocity, &mut Position)>().collect();
    rows.sort_by_key(|row| row.0);
    let [(a, (va, pa)), (b, (vb, pb))] = rows.as_mut_slice() else {
        panic!("expected two rows")
    };
    assert_eq!((*a, *b), (first, second));
    std::mem::swap(*va, *vb);
    pa.0 += va.0;
    pb.0 += vb.0;
    assert_eq!(world.get(first), Some(&Position(5)));
    assert_eq!(world.get(second), Some(&Position(8)));
    assert_eq!(world.get(only_position), Some(&Position(5)));
}

#[test]
fn queries_support_one_through_six_terms_and_repeated_reads() {
    let mut world = World::new();
    let entity = world
        .spawn()
        .with(1_u8)
        .with(2_u16)
        .with(3_u32)
        .with(4_u64)
        .with(5_i8)
        .with(6_i16)
        .id();
    assert_eq!(world.query::<(&u8,)>().count(), 1);
    let (_, (a, b)) = world.query::<(&u8, &u8)>().next().unwrap();
    assert!(std::ptr::eq(a, b));
    assert_eq!(world.query::<(&u8, &u16, &u32)>().count(), 1);
    assert_eq!(world.query::<(&u8, &u16, &u32, &u64)>().count(), 1);
    assert_eq!(world.query::<(&u8, &u16, &u32, &u64, &i8)>().count(), 1);
    let (id, (&a, &b, &c, &d, &e, f)) = world
        .query::<(&u8, &u16, &u32, &u64, &i8, &mut i16)>()
        .next()
        .unwrap();
    assert_eq!(id, entity);
    assert_eq!((a, b, c, d, e, *f), (1, 2, 3, 4, 5, 6));
    *f = 7;
    assert_eq!(world.get(entity), Some(&7_i16));
    assert_eq!(world.query::<(&u8, &String)>().count(), 0);
}

#[test]
#[should_panic(expected = "conflicting query borrows for component `u32`")]
fn duplicate_mutable_borrows_conflict_even_in_an_empty_world() {
    let mut world = World::new();
    let _query = world.query::<(&mut u32, &mut u32)>();
}

#[test]
#[should_panic(expected = "mutable access must be exclusive")]
fn shared_then_mutable_borrows_conflict_even_through_a_type_alias() {
    type Coordinate = i32;
    let mut world = World::new();
    world.spawn().with(1_i32);
    let _query = world.query::<(&Coordinate, &mut i32)>();
}

#[test]
#[should_panic(expected = "mutable access must be exclusive")]
fn mutable_then_shared_borrows_conflict_even_with_a_filter() {
    let mut world = World::new();
    let _query = world.query_filtered::<(&mut u8, &u8), With<Active>>();
}

#[test]
fn filters_intersect_membership_and_handle_absent_stores() {
    let mut world = World::new();
    let active = world.spawn().with(Position(1)).with(Active).id();
    world.spawn().with(Position(2)).with(Active).with(Paused);
    world.spawn().with(Position(3));
    world.spawn().with(Active);
    assert_eq!(
        world
            .query_filtered::<&Position, (With<Active>, Without<Paused>)>()
            .collect::<Vec<_>>(),
        [(active, &Position(1))]
    );
    assert_eq!(world.query_filtered::<&Position, With<String>>().count(), 0);
    assert_eq!(
        world.query_filtered::<&Position, Without<String>>().count(),
        3
    );
    assert_eq!(
        world
            .query_filtered::<&Position, Without<Position>>()
            .count(),
        0
    );
    assert_eq!(
        world.query_filtered::<&Position, Changed<String>>().count(),
        0
    );
}

#[test]
fn changed_tracks_insertion_replacement_and_mutable_access_per_component() {
    let mut world = World::new();
    let entity = world.spawn().with(Position(3)).with(Velocity(4)).id();
    assert_eq!(
        world
            .query_filtered::<&Velocity, Changed<Position>>()
            .count(),
        1
    );
    world.increment_change_tick();
    assert_eq!(world.change_tick(), 1);
    assert_eq!(world.get(entity), Some(&Position(3)));
    assert_eq!(world.query::<&Position>().count(), 1);
    assert_eq!(
        world
            .query_filtered::<&Velocity, Changed<Position>>()
            .count(),
        0
    );
    world.insert(entity, Position(5));
    assert_eq!(
        world
            .query_filtered::<&Velocity, Changed<Position>>()
            .count(),
        1
    );
    assert_eq!(
        world
            .query_filtered::<&Position, Changed<Velocity>>()
            .count(),
        0
    );
    world.increment_change_tick();
    world.get_mut::<Velocity>(entity).unwrap().0 += 1;
    assert_eq!(
        world
            .query_filtered::<&mut Velocity, Changed<Velocity>>()
            .count(),
        1
    );
    world.remove::<Velocity>(entity);
    assert_eq!(
        world
            .query_filtered::<&Position, Changed<Velocity>>()
            .count(),
        0
    );
}

#[test]
fn mutable_queries_mark_only_rows_actually_yielded() {
    let mut world = World::new();
    world.spawn().with(Position(0));
    world
        .spawn()
        .with(Position(1))
        .with(Velocity(0))
        .with(Paused);
    world.spawn().with(Position(2)).with(Velocity(0));
    world.spawn().with(Position(3)).with(Velocity(0));
    // Make Position the smaller set so lookup also visits an incomplete row.
    world.spawn().with(Velocity(1));
    world.spawn().with(Velocity(2));
    world.increment_change_tick();
    assert_eq!(
        world
            .query_filtered::<&mut Position, Changed<Position>>()
            .count(),
        0
    );
    let (yielded, _) = world
        .query_filtered::<(&mut Position, &Velocity), Without<Paused>>()
        .next()
        .unwrap();
    let changed: Vec<_> = world
        .query_filtered::<&Position, Changed<Position>>()
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(changed, [yielded]);
    assert_eq!(
        world
            .query_filtered::<&Velocity, Changed<Velocity>>()
            .count(),
        0
    );
}

#[test]
fn resources_are_typed_singletons_separate_from_components() {
    let mut world = World::new();
    world.spawn().with(Position(1));
    assert!(world.resource::<Position>().is_none());
    assert!(world.resource_mut::<Position>().is_none());
    assert_eq!(world.insert_resource(Position(2)), None);
    world.resource_mut::<Position>().unwrap().0 += 1;
    assert_eq!(world.insert_resource(Position(4)), Some(Position(3)));
    world.insert_resource(7_u32);
    assert_eq!(world.resource(), Some(&Position(4)));
    assert_eq!(world.resources.get(), Some(&7_u32));
    assert_eq!(world.query::<&Position>().next().unwrap().1, &Position(1));
}

#[test]
fn events_publish_in_order_and_expire_on_the_next_update() {
    let mut world = World::new();
    world.insert_resource(Events::<String>::new());
    let events = world.resource_mut::<Events<String>>().unwrap();
    events.send("joined".into());
    events.send("moved".into());
    assert!(events.read().is_empty());
    events.update();
    events.send("left".into());
    assert_eq!(events.read(), ["joined", "moved"]);
    assert_eq!(events.read(), ["joined", "moved"]);
    events.update();
    assert_eq!(events.read(), ["left"]);
    events.update();
    assert!(events.read().is_empty());
}

#[test]
fn commands_are_deferred_and_applied_in_order_against_live_generations() {
    let mut world = World::new();
    let old = world.spawn().with(Position(1)).id();
    let kept = world.spawn().with(Position(2)).id();
    let mut commands = Commands::new();
    for (entity, _) in world.query::<&Position>() {
        commands.insert(entity, Velocity(3));
    }
    commands.insert(kept, Velocity(4));
    commands.despawn(old);
    commands.spawn(|entity| {
        entity.with(Position(5)).with(Active);
    });
    commands.insert(old, Velocity(99));
    commands.despawn(old);
    assert!(world.is_alive(old));
    assert_eq!(world.query::<&Velocity>().count(), 0);
    assert_eq!(world.query::<&Active>().count(), 0);
    world.increment_change_tick();
    world.apply(commands);
    assert!(!world.is_alive(old));
    assert_eq!(
        world
            .query_filtered::<&Velocity, Changed<Velocity>>()
            .collect::<Vec<_>>(),
        [(kept, &Velocity(4))]
    );
    let (new, value) = world
        .query_filtered::<&Position, With<Active>>()
        .next()
        .unwrap();
    assert_eq!(value, &Position(5));
    assert_eq!(new.index(), old.index());
    assert!(world.get::<Velocity>(new).is_none());
}

#[test]
fn deferred_removal_respects_command_order_and_entity_generations() {
    let mut world = World::new();
    let live = world.spawn().with(Position(3)).with(Active).id();
    let stale = world.spawn().with(Position(4)).id();
    let mut queue = Commands::new();
    for (entity, _) in world.query::<&Position>() {
        queue.remove::<Position>(entity);
    }
    queue.remove::<Active>(live);
    queue.insert(live, Position(8));
    assert_eq!(world.get::<Position>(live), Some(&Position(3)));
    world.despawn(stale);
    let new = world.spawn().with(Position(9)).id();
    world.apply(queue);
    assert_eq!(world.get::<Position>(new), Some(&Position(9)));
    assert_eq!(world.get::<Position>(live), Some(&Position(8)));
    assert!(world.get::<Active>(live).is_none());
}

#[test]
fn scene_teardown_returns_the_resource_without_disturbing_other_types() {
    let mut world = World::new();
    world.insert_resource(String::from("lobby"));
    world.insert_resource(7_u32);
    assert_eq!(world.remove_resource::<String>().as_deref(), Some("lobby"));
    assert_eq!(world.remove_resource::<String>(), None);
    assert_eq!(world.resource::<u32>(), Some(&7));
    assert_eq!(world.insert_resource(String::from("match")), None);
}

#[test]
fn systems_can_share_an_event_queue_without_resetting_it() {
    let mut world = World::new();
    world.resource_or_insert_with(Events::new).send(41_u32);
    let events = world.resource_or_insert_with::<Events<u32>>(|| panic!("already initialized"));
    events.send(42);
    events.update();
    assert_eq!(events.read(), &[41, 42]);
}

#[test]
fn draining_moves_published_payloads_and_keeps_the_next_batch() {
    let mut queue = Events::new();
    queue.send(String::from("first"));
    queue.send(String::from("second"));
    queue.update();
    queue.send(String::from("next"));
    assert_eq!(queue.drain().next().as_deref(), Some("first"));
    assert!(queue.read().is_empty());
    queue.update();
    assert_eq!(queue.drain().collect::<Vec<_>>(), ["next"]);
}

#[test]
fn disjunction_updates_both_groups_without_yielding_overlaps_twice() {
    use realm_ecs::Or;
    let mut world = World::new();
    let a = world.spawn().with(Active).with(Position(0)).id();
    let b = world.spawn().with(Paused).with(Position(0)).id();
    let both = world
        .spawn()
        .with(Active)
        .with(Paused)
        .with(Position(0))
        .id();
    let neither = world.spawn().with(Position(0)).id();
    for (_, position) in world.query_filtered::<&mut Position, Or<With<Active>, With<Paused>>>() {
        position.0 += 1;
    }
    for entity in [a, b, both] {
        assert_eq!(world.get::<Position>(entity), Some(&Position(1)));
    }
    assert_eq!(world.get::<Position>(neither), Some(&Position(0)));
}

#[test]
fn additions_differ_from_replacements_and_follow_reinsertions() {
    use realm_ecs::Added;
    let mut world = World::new();
    let id = world.spawn().with(Position(1)).id();
    assert_eq!(
        world.query_filtered::<&Position, Added<Position>>().count(),
        1
    );
    world.increment_change_tick();
    world.insert(id, Position(2));
    assert_eq!(
        world.query_filtered::<&Position, Added<Position>>().count(),
        0
    );
    assert_eq!(
        world
            .query_filtered::<&Position, Changed<Position>>()
            .count(),
        1
    );
    world.remove::<Position>(id);
    world.insert(id, Position(3));
    world.insert(id, Position(4));
    assert_eq!(
        world
            .query_filtered::<&Position, Added<Position>>()
            .next()
            .unwrap()
            .1
            .0,
        4
    );
}

#[test]
fn merging_command_buffers_preserves_order_and_empties_the_source() {
    let mut world = World::new();
    let entity = world.spawn().id();
    let mut first = Commands::new();
    let mut second = Commands::new();
    first.insert(entity, Position(1));
    second.insert(entity, Position(2));
    second.insert(entity, Position(3));
    first.append(&mut second);
    world.apply(second);
    assert_eq!(world.get::<Position>(entity), None);
    world.apply(first);
    assert_eq!(world.get::<Position>(entity), Some(&Position(3)));
}
