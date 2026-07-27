use crate::assets::AssetsCollection;
use crate::map::GridTranslationHelper;
use crate::map::generate_map;
use crate::navigation::ArcNavmesh;
use crate::prelude::*;
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default, States)]
pub enum DebugNavmeshState {
    #[default]
    Hidden,
    Visible,
}

#[derive(Component)]
pub struct DebugNavmeshTile;

pub struct DebugNavmeshPlugin;
impl Plugin for DebugNavmeshPlugin {
    fn build(&self, app: &mut App) {
        // Спавн — на `OnEnter(Visible)`, despawn — на `DespawnOnExit` ниже: обе
        // стороны живут в `StateTransition`, поэтому старый и новый слой не могут
        // сосуществовать кадр. Тумблерам достаточно `NextState::set(..)`.
        app.insert_state(DebugNavmeshState::Hidden)
            .add_systems(OnEnter(DebugNavmeshState::Visible), spawn_navmesh_tiles);

        if config().debug.is_navmesh {
            app.add_systems(
                OnExit(AppState::Loading),
                (|mut next_state: ResMut<NextState<DebugNavmeshState>>| {
                    next_state.set(DebugNavmeshState::Visible);
                })
                .after(generate_map),
            );
        }
    }
}

fn spawn_navmesh_tiles(
    mut commands: Commands,
    arc_navmesh: Res<ArcNavmesh>,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<AssetsCollection>,
) {
    let mesh = Mesh::from(Rectangle::new(config().tile.size, config().tile.size));
    let mesh_handle = meshes.add(mesh);

    arc_navmesh
        .read()
        .navtiles
        .for_each_tile_mut(|navtile, tile_pos| {
            commands.spawn((
                DebugNavmeshTile,
                DespawnOnExit(DebugNavmeshState::Visible),
                Mesh2d(mesh_handle.clone()),
                MeshMaterial2d(if navtile.is_passable() {
                    assets.navmesh_passable.clone()
                } else {
                    assets.navmesh_impassable.clone()
                }),
                Transform::from_translation(
                    tile_pos
                        .grid_tile_center_to_world()
                        .extend(TILE_Z_INDEX + 1.0),
                ),
            ));
        });
}
