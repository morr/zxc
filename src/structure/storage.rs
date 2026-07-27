use crate::map::TileItem;
use crate::map::WorldTranslationHelper;
use crate::navigation::Navmesh;
use crate::prelude::*;
use crate::structure::STORAGE_SIZE;
#[derive(Component, Reflect, Default)]
#[reflect(Component)]
#[require(Name = Name::new("Storage"), Sprite, Transform)]
pub struct Storage;

impl Storage {
    pub fn spawn(
        grid_tile: IVec2,
        commands: &mut Commands,
        texture: Handle<Image>,
        navmesh: &mut Navmesh,
    ) {
        // let size = IVec2::new(STORAGE_SIZE, STORAGE_SIZE);
        let tile_item = TileItem {
            grid_tile,
            width: STORAGE_SIZE,
            height: STORAGE_SIZE,
            aspect_ratio: 1.0,
            z_index: STRUCTURE_Z_INDEX,
            movement_cost: config().movement_cost.furniture,
        };

        let id = commands
            .spawn((
                Storage,
                Sprite {
                    image: texture,
                    // custom_size: Some(size.grid_tile_edge_to_world()),
                    custom_size: Some(tile_item.sprite_size()),
                    ..default()
                },
                // Transform::from_translation(
                //     (grid_tile.grid_tile_edge_to_world() + size.grid_tile_edge_to_world() / 2.0)
                //         .extend(STRUCTURE_Z_INDEX),
                // ),
                tile_item.sprite_transform(None),
            ))
            // .insert(ShowAabbGizmo {
            //     colo: Some(Color::srgba(1.0, 1.0, 1.0, 0.25)),
            // })
            .id();

        // navmesh.update_cost(
        //     (grid_tile.x)..(grid_tile.x + size.x),
        //     (grid_tile.y)..(grid_tile.y + size.y),
        //     Navtile::config_cost_to_pathfinding_cost(config().movement_cost.furniture),
        // );
        // navmesh.add_occupant::<Storage>(&id, grid_tile.x, grid_tile.y);
        tile_item.sync_navmesh::<Storage>(id, navmesh);
    }
}

pub fn find_nearest_storage(
    carryable_grid_tile: IVec2,
    storages_query: &Query<(Entity, &Storage, &Transform)>,
) -> Option<(Entity, IVec2)> {
    storages_query
        .iter()
        .map(|(entity, _storage, transform)| {
            let storage_grid_tile = transform.translation.truncate().world_pos_to_grid();
            let distance = carryable_grid_tile.distance_squared(storage_grid_tile);
            (entity, storage_grid_tile, distance)
        })
        .min_by(|(_, _, dist_a), (_, _, dist_b)| {
            dist_a
                .partial_cmp(dist_b)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(entity, storage_grid_tile, _)| (entity, storage_grid_tile))
}
