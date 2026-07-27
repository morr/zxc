use crate::assets::AssetsCollection;
use crate::map::GridTranslationHelper;
use crate::navigation::ArcNavmesh;
use crate::prelude::*;
/// Sub-state от `Playing`; начальное значение — из конфига, поэтому
/// инициализирующая система в `OnExit(Loading)` больше не нужна: при входе в
/// `Playing` состояние создаётся уже в нужном значении и `OnEnter(Visible)`
/// срабатывает сам.
#[derive(Debug, Clone, Eq, PartialEq, Hash, SubStates)]
#[source(AppState = AppState::Playing)]
pub enum DebugNavmeshState {
    Hidden,
    Visible,
}

impl Default for DebugNavmeshState {
    fn default() -> Self {
        if config().debug.is_navmesh {
            Self::Visible
        } else {
            Self::Hidden
        }
    }
}

#[derive(Component)]
pub struct DebugNavmeshTile;

pub struct DebugNavmeshPlugin;
impl Plugin for DebugNavmeshPlugin {
    fn build(&self, app: &mut App) {
        // Спавн — на `OnEnter(Visible)`, despawn — на `DespawnOnExit` ниже: обе
        // стороны живут в `StateTransition`, поэтому старый и новый слой не могут
        // сосуществовать кадр. Тумблерам достаточно `NextState::set(..)`.
        app.add_sub_state::<DebugNavmeshState>()
            .add_systems(OnEnter(DebugNavmeshState::Visible), spawn_navmesh_tiles);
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
