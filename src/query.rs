use std::marker::PhantomData;

use crate::{Entity, World};

/// Requires the entity to have component `T`.
pub struct With<T>(PhantomData<fn() -> T>);

/// Requires the entity to have no component `T`.
pub struct Without<T>(PhantomData<fn() -> T>);

/// Requires a component inserted, replaced or mutably borrowed during the
/// current world change tick. Each mutable query item is marked when yielded.
pub struct Changed<T>(PhantomData<fn() -> T>);

/// Matches either predicate. For example, `Or<With<Player>, With<Enemy>>`
/// selects both factions in a single pass, yielding a shared entity only once.
pub struct Or<A, B>(PhantomData<fn() -> (A, B)>);

/// Matches components newly attached in this change tick. Replacing an
/// existing component counts as a change but preserves its original insertion.
pub struct Added<T>(PhantomData<fn() -> T>);

/// A built-in query predicate. Tuples of predicates match when every member matches.
pub trait QueryFilter: filters::Filter {}
impl<F: filters::Filter> QueryFilter for F {}

/// The references returned by a query. Use a component reference or a tuple
/// of up to six references, mixing shared and exclusive access as needed.
pub trait QueryData {
    /// The component references for one matching entity.
    type Item<'w>;

    /// Iterates over matching entities in the world using filter `F`.
    fn iter_filtered<F: QueryFilter>(
        world: &mut World,
    ) -> impl Iterator<Item = (Entity, Self::Item<'_>)>;
}

impl World {
    /// Yields each entity that has every requested component, in unspecified order.
    /// The references from multiple rows may be held at the same time.
    ///
    /// The world stays borrowed while any yielded reference is in use. Queue
    /// structural changes in [`Commands`](crate::Commands) during iteration.
    ///
    /// ```compile_fail,E0499
    /// use realm_ecs::World;
    ///
    /// let mut world = World::new();
    /// let entity = world.spawn().with(1_u32).id();
    /// let (_, value) = world.query::<&mut u32>().next().unwrap();
    /// world.despawn(entity);
    /// *value += 1;
    /// ```
    ///
    /// # Panics
    ///
    /// Panics if a component requested mutably occurs elsewhere in the query.
    pub fn query<Q: QueryData>(&mut self) -> impl Iterator<Item = (Entity, Q::Item<'_>)> {
        self.query_filtered::<Q, ()>()
    }

    /// Like [`query`](Self::query), restricted by [`With`], [`Without`],
    /// [`Changed`] or a tuple of those filters. Filters see a row before its
    /// mutable query items are marked changed.
    ///
    /// ```
    /// use realm_ecs::{With, Without, World};
    ///
    /// struct Active;
    /// struct Paused;
    /// let mut world = World::new();
    /// let entity = world.spawn().with(5_i32).with(Active).id();
    /// let rows: Vec<_> = world.query_filtered::<&i32, (With<Active>, Without<Paused>)>()
    ///     .collect();
    /// assert_eq!(rows, [(entity, &5)]);
    /// ```
    ///
    /// # Panics
    ///
    /// Panics on conflicting component borrows, even if no entities match.
    pub fn query_filtered<Q: QueryData, F: QueryFilter>(
        &mut self,
    ) -> impl Iterator<Item = (Entity, Q::Item<'_>)> {
        Q::iter_filtered::<F>(self)
    }
}

// Expand each tuple using the same declaration order for preparation and lookup.
macro_rules! tuples {
    ($implement:ident) => {
        $implement!(A a);
        $implement!(A a, B b);
        $implement!(A a, B b, C c);
        $implement!(A a, B b, C c, D d);
        $implement!(A a, B b, C c, D d, E e);
        $implement!(A a, B b, C c, D d, E e, F f);
    };
}

mod filters {
    use super::*;

    // Keep this trait sealed. Predicates called during iteration must access
    // only membership and change metadata, even when a value is borrowed.
    pub trait Filter {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool;
    }

    impl Filter for () {
        fn prepare(_: &World) -> impl Fn(Entity) -> bool {
            |_| true
        }
    }

    impl<A: Filter, B: Filter> Filter for Or<A, B> {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool {
            let left = A::prepare(world);
            let right = B::prepare(world);
            move |entity| left(entity) || right(entity)
        }
    }

    impl<T: 'static> Filter for Added<T> {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool {
            let store = world.store::<T>();
            let tick = world.change_tick();
            move |entity| {
                store
                    .and_then(|store| store.entry(entity))
                    .is_some_and(|entry| entry.added == tick)
            }
        }
    }

    impl<T: 'static> Filter for With<T> {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool {
            let store = world.store::<T>();
            move |entity| store.is_some_and(|store| store.entry(entity).is_some())
        }
    }

    impl<T: 'static> Filter for Without<T> {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool {
            let has = With::<T>::prepare(world);
            move |entity| !has(entity)
        }
    }

    impl<T: 'static> Filter for Changed<T> {
        fn prepare(world: &World) -> impl Fn(Entity) -> bool {
            let store = world.store::<T>();
            let tick = world.change_tick();
            move |entity| {
                store
                    .and_then(|store| store.entry(entity))
                    .is_some_and(|entry| entry.changed.get() == tick)
            }
        }
    }

    macro_rules! filter_tuple {
        ($($ty:ident $part:ident),+) => {
            impl<$($ty: Filter),+> Filter for ($($ty,)+) {
                fn prepare(world: &World) -> impl Fn(Entity) -> bool {
                    $(let $part = $ty::prepare(world);)+
                    move |entity| $($part(entity))&&+
                }
            }
        };
    }
    tuples!(filter_tuple);
}

mod fetch {
    use super::*;
    use crate::storage::Entry;
    use std::any::{TypeId, type_name};

    #[derive(Default)]
    pub struct Plan<'w> {
        accesses: Vec<(TypeId, bool)>,
        driver: Option<&'w [Entity]>,
    }

    impl<'w> Plan<'w> {
        fn add<T: 'static>(&mut self, mutable: bool, entities: &'w [Entity]) {
            let ty = TypeId::of::<T>();
            assert!(
                !self
                    .accesses
                    .iter()
                    .any(|&(other, write)| other == ty && (mutable || write)),
                "conflicting query borrows for component `{}`: mutable access must be exclusive",
                type_name::<T>()
            );
            self.accesses.push((ty, mutable));
            if self
                .driver
                .is_none_or(|current| entities.len() < current.len())
            {
                self.driver = Some(entities);
            }
        }
    }

    pub trait Fetch {
        type Item<'w>;
        type Row<'w>;

        // Register every access before iteration, even for absent stores.
        fn prepare<'w>(
            world: &'w World,
            plan: &mut Plan<'w>,
        ) -> impl Fn(Entity) -> Option<Self::Row<'w>> + use<'w, Self>;

        // SAFETY: Caller exclusively borrowed the world, validated every access,
        // and materializes each entity at most once.
        unsafe fn borrow<'w>(row: Self::Row<'w>, tick: u64) -> Self::Item<'w>;
    }

    fn component<'w, T: 'static>(
        world: &'w World,
        plan: &mut Plan<'w>,
        mutable: bool,
    ) -> impl Fn(Entity) -> Option<&'w Entry<T>> + use<'w, T> {
        let store = world.store::<T>();
        plan.add::<T>(
            mutable,
            store.map_or(&[], |store| store.entities.as_slice()),
        );
        move |entity| store?.entry(entity)
    }

    impl<'q, T: 'static> Fetch for &'q T {
        type Item<'w> = &'w T;
        type Row<'w> = &'w Entry<T>;

        fn prepare<'w>(
            world: &'w World,
            plan: &mut Plan<'w>,
        ) -> impl Fn(Entity) -> Option<Self::Row<'w>> + use<'w, 'q, T> {
            component(world, plan, false)
        }

        unsafe fn borrow<'w>(row: Self::Row<'w>, _: u64) -> Self::Item<'w> {
            // SAFETY: The validated plan permits only shared access to this type.
            unsafe { &*row.value.get() }
        }
    }

    impl<'q, T: 'static> Fetch for &'q mut T {
        type Item<'w> = &'w mut T;
        type Row<'w> = &'w Entry<T>;

        fn prepare<'w>(
            world: &'w World,
            plan: &mut Plan<'w>,
        ) -> impl Fn(Entity) -> Option<Self::Row<'w>> + use<'w, 'q, T> {
            component(world, plan, true)
        }

        unsafe fn borrow<'w>(row: Self::Row<'w>, tick: u64) -> Self::Item<'w> {
            row.changed.set(tick);
            // SAFETY: The validated plan has one access to this type, and the
            // driver yields each entity once. Storage stays fixed for 'w.
            unsafe { &mut *row.value.get() }
        }
    }

    macro_rules! fetch_tuple {
        ($($ty:ident $part:ident),+) => {
            impl<$($ty: Fetch),+> Fetch for ($($ty,)+) {
                type Item<'w> = ($($ty::Item<'w>,)+);
                type Row<'w> = ($($ty::Row<'w>,)+);

                fn prepare<'w>(world: &'w World, plan: &mut Plan<'w>)
                    -> impl Fn(Entity) -> Option<Self::Row<'w>> + use<'w, $($ty),+>
                {
                    $(let $part = $ty::prepare(world, plan);)+
                    move |entity| Some(($($part(entity)?,)+))
                }

                unsafe fn borrow<'w>(row: Self::Row<'w>, tick: u64) -> Self::Item<'w> {
                    let ($($part,)+) = row;
                    // SAFETY: All tuple members registered their accesses in the
                    // same plan and each receives its corresponding row once.
                    unsafe { ($($ty::borrow($part, tick),)+) }
                }
            }
        };
    }
    tuples!(fetch_tuple);

    impl<Q: Fetch> QueryData for Q {
        type Item<'w> = Q::Item<'w>;

        fn iter_filtered<F: QueryFilter>(
            world: &mut World,
        ) -> impl Iterator<Item = (Entity, Q::Item<'_>)> {
            let tick = world.change_tick();
            let mut plan = Plan::default();
            let lookup = Q::prepare(world, &mut plan);
            let matches = F::prepare(world);
            plan.driver
                .unwrap_or_default()
                .iter()
                .copied()
                .filter_map(move |entity| {
                    if !matches(entity) {
                        return None;
                    }
                    let row = lookup(entity)?;
                    // SAFETY: The iterator holds the world's exclusive borrow. All
                    // accesses were checked during preparation, filters only read
                    // metadata, and a sparse set contains each entity at most once.
                    Some((entity, unsafe { Q::borrow(row, tick) }))
                })
        }
    }
}
