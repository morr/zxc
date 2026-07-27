mod apply_default_global_config;

mod carryable {
    use zxc::assets::AssetsCollection;
    use zxc::assets::MeshesCollection;
    use zxc::carryable::CarriedBy;
    use zxc::carryable::Carryable;
    use zxc::carryable::CarryableKind;
    use zxc::carryable::CarryablePlugin;
    use zxc::carryable::Carrying;
    use zxc::carryable::FoodStock;
    use zxc::map::GridTranslationHelper;
    use zxc::movable::SimPosition;
    use zxc::navigation::ArcNavmesh;
    use zxc::pawn::Pawn;
    use zxc::pawn::PawnDeathEvent;
    use zxc::pawn::PawnDeathReason;
    use zxc::prelude::*;

    /// Смерть несущей пешки вываливает инвентарь на её тайл: предмет снова в
    /// мире (меш, оккупация навмеша), количество вернулось в `FoodStock`, а
    /// связь `CarriedBy`/`Carrying` разорвана. Пешки не despawn'ятся, так что
    /// без явного сброса еда утекала бы из экономики навсегда.
    #[test]
    fn pawn_death_drops_carried_items_to_the_ground() {
        let mut app = App::new();

        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            bevy::state::app::StatesPlugin,
            CarryablePlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<ColorMaterial>()
        .init_resource::<AssetsCollection>()
        .init_resource::<MeshesCollection>()
        .init_resource::<ArcNavmesh>()
        .insert_state(AppState::Playing);

        let pawn_tile = IVec2::new(3, 4);
        let pawn_id = app
            .world_mut()
            .spawn((
                Pawn::default(),
                SimPosition(pawn_tile.grid_tile_center_to_world()),
            ))
            .id();

        let amount = 5;
        // Предмет «в инвентаре»: без меша и Transform, как после pick_up;
        // его количество на складе не числится.
        let carryable_id = app
            .world_mut()
            .spawn((
                Carryable {
                    kind: CarryableKind::Food,
                    amount,
                },
                CarriedBy(pawn_id),
            ))
            .id();

        app.world_mut().commands().trigger(PawnDeathEvent {
            entity: pawn_id,
            reason: PawnDeathReason::OldAge,
        });
        app.update();

        assert_eq!(
            app.world().resource::<FoodStock>().amount,
            amount,
            "food did not return to the stock"
        );
        assert!(
            app.world().get::<CarriedBy>(carryable_id).is_none(),
            "the item is still carried"
        );
        assert!(
            app.world().get::<Carrying>(pawn_id).is_none(),
            "the dead pawn still has an inventory"
        );
        assert!(
            app.world().get::<Transform>(carryable_id).is_some(),
            "the dropped item did not return to the world"
        );

        let navmesh = app.world().resource::<ArcNavmesh>();
        let occupants: Vec<Entity> = navmesh
            .read()
            .get_occupants::<Carryable>(pawn_tile.x, pawn_tile.y)
            .copied()
            .collect();
        assert_eq!(
            occupants,
            vec![carryable_id],
            "the dropped item does not occupy the pawn's tile"
        );
    }
}
