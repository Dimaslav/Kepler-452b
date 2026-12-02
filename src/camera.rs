use bevy::camera::{Exposure, Hdr, PhysicalCameraParameters};
use bevy::core_pipeline::prepass::DepthPrepass;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::{Bloom, BloomCompositeMode};
use bevy::post_process::effect_stack::Vignette;
use bevy::prelude::*;
use bevy::render::view::Msaa;

use crate::graphics::palette::{exposure, fog as fog_pal, postfx};
use crate::player::{PLAYER_HEIGHT, Player};
use crate::state::GameState;
use crate::world::{SpawnPoint, WorldMap};

// ==================== ТЮНИНГ КАМЕРЫ ====================

const CAMERA_DISTANCE: f32 = 6.8;
const CAMERA_HEIGHT: f32 = 0.55;

const PLAYER_START_YAW: f32 = 0.0;
const PLAYER_START_PITCH: f32 = 0.28;

const FP_EYE_OFFSET: f32 = PLAYER_HEIGHT * 0.42;

/// Дефолтный FOV. `settings::GraphicsSettings::default()` тоже ставит 78°.
pub const DEFAULT_FOV_DEG: f32 = 78.0;
pub const NEAR_CLIP: f32 = 0.15;
pub const FAR_CLIP: f32 = 15_000.0;

// ==================== КОМПОНЕНТЫ / СЕТЫ ====================

#[derive(Component)]
pub struct MainCamera;

/// Общий Set, чтобы `underwater`/`scene`/`logging` могли явно
/// указать `.after(camera_follow)`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraOrderSet {
    BeforeCameraFollow,
    Follow,
    AfterCameraFollow,
}

// ==================== EXPOSURE ====================

pub fn exposure_ev100(ev100: f32) -> Exposure {
    Exposure::from_physical_camera(PhysicalCameraParameters {
        aperture_f_stops: (2.0f32.powf(ev100)).sqrt(),
        shutter_speed_s: 1.0,
        sensitivity_iso: 100.0,
        sensor_height: 24.0,
    })
}

// ==================== SETUP ====================

pub fn setup_cameras(mut commands: Commands, spawn_point: Res<SpawnPoint>) {
    let spawn_pos = spawn_point.0;

    let forward = Vec3::new(PLAYER_START_YAW.sin(), 0.0, -PLAYER_START_YAW.cos());
    let horizontal = CAMERA_DISTANCE * PLAYER_START_PITCH.cos();
    let vertical = CAMERA_DISTANCE * PLAYER_START_PITCH.sin();

    let player_center = spawn_pos + Vec3::Y * (PLAYER_HEIGHT * 0.5 + 0.12);
    let target = player_center + Vec3::Y * (PLAYER_HEIGHT * 0.35);
    let camera_start = target - forward * horizontal + Vec3::Y * (CAMERA_HEIGHT + vertical);

    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: DEFAULT_FOV_DEG.to_radians(),
            near: NEAR_CLIP,
            far: FAR_CLIP,
            ..default()
        }),
        Transform::from_translation(camera_start).looking_at(target, Vec3::Y),
        MainCamera,
        Hdr,
        exposure_ev100(exposure::EV_INITIAL),
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: postfx::BLOOM_INTENSITY,
            low_frequency_boost: postfx::BLOOM_LOW_FREQ_BOOST,
            low_frequency_boost_curvature: postfx::BLOOM_LOW_FREQ_CURVATURE,
            high_pass_frequency: postfx::BLOOM_HIGH_PASS,
            composite_mode: BloomCompositeMode::EnergyConserving,
            ..default()
        },
        Vignette {
            intensity: postfx::VIGNETTE_INTENSITY,
            radius: postfx::VIGNETTE_RADIUS,
            smoothness: postfx::VIGNETTE_SMOOTHNESS,
            ..default()
        },
        DistanceFog {
            color: Color::srgb(fog_pal::DAY.x, fog_pal::DAY.y, fog_pal::DAY.z),
            falloff: FogFalloff::Exponential {
                density: fog_pal::BASE_DENSITY,
            },
            ..default()
        },
        Msaa::Off,
        DepthPrepass,
    ));
}

// ==================== FOLLOW ====================

pub fn camera_follow(
    mut player_query: Query<(&Transform, &Player, &mut Visibility), Without<MainCamera>>,
    mut camera_query: Query<&mut Transform, With<MainCamera>>,
    map: Res<WorldMap>,
) {
    let Ok((pt, player, mut vis)) = player_query.single_mut() else {
        return;
    };
    let Ok(mut ct) = camera_query.single_mut() else {
        return;
    };

    let pitch = player.pitch.clamp(-1.2, 1.2);

    if player.first_person {
        *vis = Visibility::Hidden;

        let dir = Vec3::new(
            player.yaw.sin() * pitch.cos(),
            -pitch.sin(),
            -player.yaw.cos() * pitch.cos(),
        )
        .normalize();

        let eye = pt.translation + Vec3::Y * FP_EYE_OFFSET;
        ct.translation = eye;
        ct.look_at(eye + dir, Vec3::Y);
        return;
    }

    *vis = Visibility::Inherited;

    let forward = Vec3::new(player.yaw.sin(), 0.0, -player.yaw.cos());
    let horizontal = CAMERA_DISTANCE * pitch.cos();
    let vertical = CAMERA_DISTANCE * pitch.sin();

    let target = pt.translation + Vec3::Y * (PLAYER_HEIGHT * 0.7);
    let mut new_pos = target - forward * horizontal + Vec3::Y * (CAMERA_HEIGHT + vertical);

    let ground_at_cam = map.sample(new_pos.x, new_pos.z).elevation;
    let mid = (target + new_pos) * 0.5;
    let ground_at_mid = map.sample(mid.x, mid.z).elevation;

    let min_y = (ground_at_cam + 0.35).max(ground_at_mid + 0.25);
    if new_pos.y < min_y {
        new_pos.y = min_y;
    }

    ct.translation = new_pos;
    ct.look_at(target, Vec3::Y);
}

// ==================== ПЛАГИН ====================

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (
                CameraOrderSet::BeforeCameraFollow,
                CameraOrderSet::Follow,
                CameraOrderSet::AfterCameraFollow,
            )
                .chain(),
        );

        app.add_systems(Startup, setup_cameras).add_systems(
            Update,
            camera_follow
                .in_set(CameraOrderSet::Follow)
                .run_if(in_state(GameState::Playing)),
        );
    }
}
