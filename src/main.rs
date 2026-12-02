mod audio;
mod building;
mod camera;
mod combat;
mod crafting;
mod creature;
mod day_night;
mod discovery;
mod gathering;
mod graphics; // ← НОВОЕ
mod hud;
mod inventory;
mod journal;
mod logging;
mod map_render;
mod minimap;
mod pause;
mod player;
mod savegame;
mod scene;
mod settings;
mod state;
mod underwater;
mod util;
mod vegetation;
mod vegetation_shapes;
mod water;
mod waypoints;
mod weather;
mod woodcutting;
mod world;

use bevy::diagnostic::FrameTimeDiagnosticsPlugin;
use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Бесконечная планета — Kepler-442b".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .init_state::<state::GameState>()
        .insert_resource(ClearColor(Color::srgb(0.04, 0.06, 0.12)))
        .add_plugins((
            world::WorldPlugin,
            water::WaterPlugin,
            underwater::UnderwaterPlugin,
            scene::ScenePlugin,
            camera::CameraPlugin,
        ))
        .add_plugins((
            player::PlayerPlugin,
            day_night::DayNightPlugin,
            vegetation::VegetationPlugin,
            creature::CreaturePlugin,
            discovery::DiscoveryPlugin,
        ))
        .add_plugins((
            minimap::MinimapPlugin,
            settings::SettingsPlugin,
            hud::HudPlugin,
            logging::LoggingPlugin,
            pause::PausePlugin,
        ))
        .add_plugins((
            inventory::InventoryPlugin,
            woodcutting::WoodcuttingPlugin,
            gathering::GatheringPlugin,
            building::BuildingPlugin,
        ))
        .add_plugins((
            audio::AudioPlugin,
            weather::WeatherPlugin,
            savegame::SavePlugin,
            crafting::CraftingPlugin,
        ))
        .add_plugins(combat::CombatPlugin)
        .add_plugins(waypoints::WaypointsPlugin)
        .add_plugins(journal::JournalPlugin)
        .run();
}
