mod apply_default_global_config;

mod movable {
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use bevy::time::TimeUpdateStrategy;
    use zxc::map::GridTranslationHelper;
    use zxc::movable::Movable;
    use zxc::movable::MovablePlugin;
    use zxc::movable::MovableState;
    use zxc::movable::SimPosition;
    use zxc::navigation::ArcNavmesh;
    use zxc::navigation::OccupationChangeEvent;
    use zxc::prelude::*;

    /// Пешка идёт по прямой через несколько тайлов за один фиксированный шаг.
    /// До переезда движения в `FixedUpdate` оккупация синхронизировалась по
    /// «тайл в начале кадра → тайл в конце», и промежуточные тайлы
    /// проскакивались; здесь проверяется, что отмечен каждый пересечённый.
    #[test]
    fn crossing_several_tiles_in_one_step_reports_every_tile() {
        let mut app = App::new();

        app.add_plugins((
            MinimalPlugins,
            bevy::state::app::StatesPlugin,
            MovablePlugin,
        ))
        .init_resource::<ArcNavmesh>()
        .insert_state(AppState::Playing)
        // `Time<Virtual>` режет дельту по `max_delta` (250 мс по умолчанию),
        // поэтому шаг и ручная дельта заведомо меньше него
        .insert_resource(Time::<Fixed>::from_seconds(0.1))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            200,
        )));

        let reported_tiles: Arc<Mutex<Vec<IVec2>>> = Arc::default();
        let collected = reported_tiles.clone();
        app.add_observer(move |event: On<OccupationChangeEvent>| {
            collected.lock().unwrap().extend(event.0.iter().copied());
        });

        let path: VecDeque<IVec2> = (1..=4).map(|x| IVec2::new(x, 0)).collect();
        let end_tile = IVec2::new(4, 0);
        let start_world = IVec2::ZERO.grid_tile_center_to_world();

        let entity = app
            .world_mut()
            .spawn((
                Movable {
                    // хватает, чтобы пройти все четыре тайла за один шаг
                    speed: config().tile.size * 100.0,
                    path,
                    state: MovableState::Moving(end_tile),
                },
                Transform::from_translation(start_world.extend(0.0)),
            ))
            .id();

        // тег состояния ставится через `to_moving`, здесь состояние задано полем
        app.world_mut()
            .entity_mut(entity)
            .insert(zxc::movable::MovableStateMovingTag);

        // первый апдейт инициализирует время, второй прогоняет фиксированный шаг
        app.update();
        app.update();

        let tiles = reported_tiles.lock().unwrap().clone();
        for tile_x in 0..=4 {
            assert!(
                tiles.contains(&IVec2::new(tile_x, 0)),
                "tile {tile_x} was skipped, reported: {tiles:?}"
            );
        }

        let sim_position = app.world().get::<SimPosition>(entity).unwrap();
        assert_eq!(sim_position.0, end_tile.grid_tile_center_to_world());
    }
}
