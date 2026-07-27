#[macro_export]
macro_rules! ensure_state {
    // For loops - uses continue
    (loop: $expected_pattern:pat, $current_state:expr) => {
        match $current_state {
            $expected_pattern => {}
            _ => {
                trace!(
                    "Got {:?} while expected pattern {:?} by Query<With<_>> param",
                    $current_state,
                    stringify!($expected_pattern),
                );
                continue;
            }
        }
    };
    (loop: $expected_state:expr, $current_state:expr) => {
        if $current_state != $expected_state {
            trace!(
                "Got {:?} while expected {:?} by Query<With<_>> param",
                $current_state, $expected_state,
            );
            continue;
        }
    };

    // For functions - uses return
    (fn: $expected_pattern:pat, $current_state:expr) => {
        match $current_state {
            $expected_pattern => {}
            _ => {
                trace!(
                    "Got {:?} while expected pattern {:?} by Query<With<_>> param",
                    $current_state,
                    stringify!($expected_pattern),
                );
                return;
            }
        }
    };
    (fn: $expected_state:expr, $current_state:expr) => {
        if $current_state != $expected_state {
            trace!(
                "Got {:?} while expected {:?} by Query<With<_>> param",
                $current_state, $expected_state,
            );
            return;
        }
    };
}

#[macro_export]
macro_rules! continue_unless {
    ($expected_pattern:pat, $current_state:expr) => {
        match $current_state {
            $expected_pattern => {}
            _ => {
                continue;
            }
        }
    };
    ($expected_state:expr, $current_state:expr) => {
        if $current_state != $expected_state {
            continue;
        }
    };
}

#[macro_export]
macro_rules! return_unless {
    ($expected_pattern:pat, $current_state:expr) => {
        match $current_state {
            $expected_pattern => {}
            _ => {
                return;
            }
        }
    };
    ($expected_state:expr, $current_state:expr) => {
        if $current_state != $expected_state {
            return;
        }
    };
}

/// Generates unit tag components for a state machine group where at most one
/// tag may be present on an entity at a time. Insert them **only** through the
/// generated `Tag::set(commands, entity)`: it removes the sibling tags and
/// inserts its own in the same `EntityCommands` batch, so two transitions in
/// one frame leave exactly the tag of the last one. Tags are `immutable`.
///
/// An `on_add` hook cannot do this: a hook only gets a `DeferredWorld`, so its
/// removal is queued and lands *after* a later insert, wiping the newer tag —
/// the entity ends up with a stale tag or none at all, and its state machine
/// deadlocks (this is what the old «tags seem unreliable» notes were about).
///
/// Also generates `register_types(app)` for the group — call it from the
/// owning plugin so the tags land in the type registry and become visible to
/// BRP (`filter.with` works without it, but `world.list_components` on an
/// entity and the inspector do not).
#[macro_export]
macro_rules! exclusive_state_tags {
    ($($tag:ident),+ $(,)?) => {
        // `#[reflect(Component)]` resolves `ReflectComponent` at the expansion
        // site; the consumer modules (`pawn_state`, `farm_state`, …) do not
        // import it. Import once per invocation, in this rule and not in the
        // recursive `@step` one, or the name is imported N times.
        #[allow(unused_imports)]
        use bevy::ecs::reflect::ReflectComponent;

        $crate::exclusive_state_tags!(@step [] | $($tag),+);

        /// Registers every tag of this group in the app type registry.
        pub fn register_types(app: &mut bevy::app::App) {
            $(app.register_type::<$tag>();)+
        }
    };
    (@step [$($before:ident)*] | $cur:ident $(, $rest:ident)*) => {
        #[derive(bevy::prelude::Component, Debug, Default, bevy::prelude::Reflect)]
        #[reflect(Component)]
        #[component(immutable)]
        pub struct $cur;

        impl $cur {
            /// Exclusive insert: drops the sibling tags and adds this one within
            /// the same command batch, so ordering holds even when several
            /// transitions land in one frame.
            pub fn set(
                commands: &mut bevy::prelude::Commands,
                entity: bevy::prelude::Entity,
            ) {
                commands
                    .entity(entity)
                    .remove::<($($before,)* $($rest,)*)>()
                    .insert($cur);
            }
        }

        $crate::exclusive_state_tags!(@step [$($before)* $cur] | $($rest),*);
    };
    (@step [$($before:ident)*] |) => {};
}

#[macro_export]
macro_rules! log_state_change {
    ($($arg:tt)+) => {
        debug!($($arg)+);
    };
}

#[macro_export]
macro_rules! log_event {
    ($event:expr) => {{
        let event = $event;
        debug!("Event {:?}", &event);
        event
    }};
}
