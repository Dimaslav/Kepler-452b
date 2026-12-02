//! Компонент `Choppable` + ассеты брёвен.
//!
//! Логика атаки и урона — в `combat.rs` (общая для деревьев и врагов).
//! Здесь только: setup ресурсов брёвен, компонент дерева.
//! Цвета материала — `graphics::palette::gathering`.

use bevy::prelude::*;

use crate::graphics::palette::gathering as gpal;

// ==================== КОМПОНЕНТ ====================

/// Ставится на корневой entity дерева.
#[derive(Component)]
pub struct Choppable {
    pub trunk_height: f32,
    pub trunk_radius: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub log_yield: u8,
}

// ==================== РЕСУРСЫ ====================

/// FIX (E0603): `pub` — используется в `combat.rs` для лута.
#[derive(Resource)]
pub struct LogAssets {
    pub mesh: Handle<Mesh>,
    pub mat: Handle<StandardMaterial>,
}

// ==================== SETUP ====================

fn setup_log_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let mesh = meshes.add(Cylinder::new(0.16, 0.70).mesh().resolution(10));

    let bark: Handle<Image> = server.load("textures/bark.png");
    let mat = materials.add(StandardMaterial {
        base_color: Color::srgb(gpal::LOG_ITEM.x, gpal::LOG_ITEM.y, gpal::LOG_ITEM.z),
        base_color_texture: Some(bark),
        perceptual_roughness: 0.92,
        ..default()
    });

    commands.insert_resource(LogAssets { mesh, mat });
}

// ==================== ПЛАГИН ====================

pub struct WoodcuttingPlugin;

impl Plugin for WoodcuttingPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_log_assets);
        // Атака обрабатывается в CombatPlugin::attack_system.
    }
}
