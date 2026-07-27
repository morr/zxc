use bevy::prelude::*;

#[derive(EntityEvent, Debug)]
pub struct EntityStateChangeEvent<T>(#[event_target] pub Entity, pub T);
