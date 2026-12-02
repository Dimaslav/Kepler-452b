//! Освещение игровой версии Kepler-452b.

use bevy::camera::Exposure;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::{Face, PrimitiveTopology};

use crate::camera::{CameraOrderSet, MainCamera, exposure_ev100};
use crate::day_night::{DayNightCycle, DayNightSet, Sun, SunDirection};
use crate::graphics::palette::{
    ambient as amb, exposure as exp, fog as fog_pal, moon as moon_pal, sky as sky_pal,
    sun as sun_pal, water as water_pal,
};
use crate::player::Player;
use crate::vegetation::Wind;
use crate::settings::{FogEnabled, FogFar, GraphicsSettings, ShadowQuality};
use crate::state::GameState;
use crate::underwater::UnderwaterState;
use crate::util::smoothstep;
use crate::weather::{Weather, WeatherKind};
use crate::world::{TerrainMaterials, WorldMap};

// ==================== КОНСТАНТЫ ====================

const CELESTIAL_DISC_DIST: f32 = 9000.0;
const STAR_ROT_SPEED: f32 = 0.008;
const STAR_COUNT: usize = 2500;

// ==================== SETS ====================

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneSet {
    Celestial,
    LightingState,
    Lighting,
    Atmosphere,
}

// ==================== КОМПОНЕНТЫ ====================

#[derive(Component)]
pub struct SkySphere;
#[derive(Component)]
pub struct StarSphere;
#[derive(Component)]
pub struct Celestial {
    pub offset: Vec3,
}
#[derive(Component)]
pub struct OrbitingMoon {
    pub offset: Vec3,
    pub radius: f32,
    pub speed: f32,
    pub phase: f32,
}
#[derive(Component)]
pub struct SunDisc;
#[derive(Component)]
pub struct SunHalo;
#[derive(Component)]
pub struct MoonDisc;
#[derive(Component)]
pub struct MoonLight;
#[derive(Component)]
pub struct Mote;
/// Одна часть процедурного облачного слоя.
#[derive(Component)]
struct CloudPatch {
    offset: Vec2,
    height: f32,
    speed: f32,
    base_scale: Vec3,
    coverage_rank: f32,
}

/// Общий материал облаков.
#[derive(Resource)]
struct CloudMaterial(Handle<StandardMaterial>);
#[derive(Component)]
struct Meteor {
    velocity: Vec3,
    ttl: f32,
}
#[derive(Component)]
struct LightProbe;

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Clone)]
pub struct LightingState {
    pub sun_dir: Vec3,
    pub sun_altitude: f32,
    pub time_hours: f32,
    pub daylight: f32,
    pub twilight: f32,
    pub low_sun: f32,
    pub sun_color: Vec3,
    pub sun_illuminance: f32,
    pub moon_dir: Vec3,
    pub moon_color: Vec3,
    pub moon_illuminance: f32,
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    pub sky_below: Vec3,
    pub sky_sun_glow: Vec3,
    pub sky_twilight: Vec3,
    pub ambient_color: Vec3,
    pub ambient_brightness: f32,
    pub exposure_target_ev: f32,
    pub fog_color: Vec3,
    pub fog_density: f32,
}

impl Default for LightingState {
    fn default() -> Self {
        Self {
            sun_dir: Vec3::Y,
            sun_altitude: 1.0,
            time_hours: 12.0,
            daylight: 1.0,
            twilight: 0.0,
            low_sun: 0.0,
            sun_color: sun_pal::HIGH,
            sun_illuminance: sun_pal::LUX_NOON,
            moon_dir: -Vec3::Y,
            moon_color: moon_pal::COLOR,
            moon_illuminance: 0.0,
            sky_zenith: sky_pal::ZENITH_DAY,
            sky_horizon: sky_pal::HORIZON_DAY,
            sky_below: sky_pal::BELOW_DAY,
            sky_sun_glow: sky_pal::SUN_GLOW,
            sky_twilight: sky_pal::TWILIGHT_BAND,
            ambient_color: amb::DAY,
            ambient_brightness: amb::BRIGHTNESS_DAY,
            exposure_target_ev: exp::EV_INITIAL,
            fog_color: fog_pal::DAY,
            fog_density: fog_pal::BASE_DENSITY,
        }
    }
}

#[derive(Resource)]
pub struct ExposureState {
    pub current_ev: f32,
    pub speed: f32,
}

impl Default for ExposureState {
    fn default() -> Self {
        Self {
            current_ev: exp::EV_INITIAL,
            speed: exp::ADAPT_SPEED,
        }
    }
}

#[derive(Resource)]
pub struct DebugLightingFlags {
    pub ambient_on: bool,
    pub shadows_on: bool,
    pub fog_on: bool,
    pub ssao_on: bool,
    pub freeze_sun: bool,
    pub terrain_white: bool,
    pub sun_inverted: bool,
    pub probe_visible: bool,
}

impl Default for DebugLightingFlags {
    fn default() -> Self {
        Self {
            ambient_on: true,
            shadows_on: true,
            fog_on: true,
            ssao_on: true,
            freeze_sun: false,
            terrain_white: false,
            sun_inverted: false,
            probe_visible: false,
        }
    }
}

#[derive(Resource)]
pub struct SceneMaterials {
    sun_disc: Handle<StandardMaterial>,
    stars: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct SkyDome {
    mesh: Handle<Mesh>,
    dirs: Vec<Vec3>,
}

#[derive(Resource)]
struct MeteorAssets {
    mesh: Handle<Mesh>,
    mat: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct MeteorTimer(f32);

// ============================================================
// НЕБО
// ============================================================

fn sky_color_from_state(dir: Vec3, s: &LightingState) -> [f32; 4] {
    let up = dir.y;
    let h = smoothstep(-0.06, 0.12, up);
    let zt = smoothstep(0.12, 0.72, up);

    let mut c = s.sky_below.lerp(s.sky_horizon, h);
    c = c.lerp(s.sky_zenith, zt);

    let sun_low = (1.0 - smoothstep(0.02, 0.42, s.sun_dir.y.max(0.0)))
        * smoothstep(-0.24, -0.02, s.sun_dir.y);
    if sun_low > 0.001 {
        let d2 = Vec2::new(dir.x, dir.z).normalize_or_zero();
        let s2 = Vec2::new(s.sun_dir.x, s.sun_dir.z).normalize_or_zero();
        let band = 1.0 - smoothstep(0.02, 0.45, up.abs());

        let align = d2.dot(s2).max(0.0);
        let glow = align.powi(3) * band * sun_low;
        c = c.lerp(s.sky_sun_glow, glow * 0.90);

        let anti = d2.dot(-s2).max(0.0);
        c = c.lerp(sky_pal::ANTI_GLOW, anti.powi(2) * band * sun_low * 0.22);
    }

    let twilight_mask = s.twilight * (1.0 - smoothstep(0.02, 0.28, up.abs()));
    if twilight_mask > 0.001 {
        c = c.lerp(s.sky_twilight, twilight_mask * 0.35);
    }

    [c.x, c.y, c.z, 1.0]
}

// ============================================================
// ЗВЁЗДЫ
// ============================================================

fn build_star_mesh(radius: f32) -> Mesh {
    let mut seed: u32 = 0x5EED_5EED;
    let mut rnd = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((seed >> 8) & 0xFFFFFF) as f32 / 16_777_216.0
    };

    let band_n = Vec3::new(0.30, 0.80, 0.50).normalize();

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(STAR_COUNT * 4);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(STAR_COUNT * 4);
    let mut indices: Vec<u32> = Vec::with_capacity(STAR_COUNT * 6);

    for i in 0..STAR_COUNT {
        let z = rnd() * 2.0 - 1.0;
        let a = rnd() * std::f32::consts::TAU;
        let r = (1.0 - z * z).sqrt();
        let mut dir = Vec3::new(r * a.cos(), z, r * a.sin());

        if i % 5 >= 3 {
            let dist = dir.dot(band_n);
            dir = (dir - band_n * dist * (0.80 + rnd() * 0.15)).normalize();
        }

        let pos = dir * radius;
        let size = 8.0 + rnd() * rnd() * 30.0;
        let up = if dir.x.abs() > 0.9 { Vec3::Y } else { Vec3::X };
        let t1 = dir.cross(up).normalize() * size;
        let t2 = dir.cross(t1).normalize() * size;

        let bright = 0.35 + rnd() * 0.65;
        let tint = rnd();
        let (cr, cg, cb) = if tint < 0.10 {
            (1.0, 0.85, 0.68)
        } else if tint < 0.20 {
            (0.78, 0.90, 1.0)
        } else {
            (1.0, 1.0, 1.0)
        };
        let (br, col) = if i % 5 >= 3 {
            (bright * 0.55, (0.85 * cr, 0.88 * cg, 0.95 * cb))
        } else {
            (bright, (cr, cg, cb))
        };
        let c = [col.0 * br, col.1 * br, col.2 * br, 1.0];

        let b = positions.len() as u32;
        for &off in &[t1 + t2, -t1 + t2, -t1 - t2, t1 - t2] {
            let v = pos + off;
            positions.push([v.x, v.y, v.z]);
            colors.push(c);
        }
        indices.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, Default::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

// ============================================================
// SETUP
// ============================================================

fn setup_skybox_and_celestial(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    let mut sky_mesh = Sphere::new(12_000.0).mesh().uv(64, 32);
    let dirs: Vec<Vec3> = sky_mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|a| a.as_float3())
        .map(|vs| vs.iter().map(|p| Vec3::from(*p).normalize()).collect())
        .unwrap_or_default();

    let initial = LightingState::default();
    let colors: Vec<[f32; 4]> = dirs
        .iter()
        .map(|d| sky_color_from_state(*d, &initial))
        .collect();
    sky_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);

    let sky_mat = materials.add(StandardMaterial {
        unlit: true,
        fog_enabled: false,
        cull_mode: Some(Face::Front),
        ..default()
    });
    let sky_mesh_handle = meshes.add(sky_mesh);
    commands.spawn((
        Mesh3d(sky_mesh_handle.clone()),
        MeshMaterial3d(sky_mat),
        SkySphere,
    ));
    commands.insert_resource(SkyDome {
        mesh: sky_mesh_handle,
        dirs,
    });

    let star_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.0),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let star_mesh = meshes.add(build_star_mesh(11_900.0));
    commands.spawn((
        Mesh3d(star_mesh),
        MeshMaterial3d(star_mat.clone()),
        Transform::default(),
        StarSphere,
    ));

    let giant_tex: Handle<Image> = server.load("textures/planet.png");
    let planet_mat = materials.add(StandardMaterial {
        base_color_texture: Some(giant_tex),
        perceptual_roughness: 0.95,
        fog_enabled: false,
        emissive: LinearRgba::new(0.05, 0.04, 0.03, 1.0),
        ..default()
    });
    let planet_mesh = meshes.add(Sphere::new(500.0).mesh().uv(64, 32));
    let gas_offset = Vec3::new(4200.0, 1900.0, -3300.0);
    commands.spawn((
        Mesh3d(planet_mesh),
        MeshMaterial3d(planet_mat),
        Transform::default(),
        Celestial { offset: gas_offset },
    ));

    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.88, 0.90, 0.96, 0.55),
        perceptual_roughness: 0.9,
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let ring_mesh = meshes.add(Annulus::new(750.0, 1350.0));
    commands.spawn((
        Mesh3d(ring_mesh),
        MeshMaterial3d(ring_mat),
        Transform {
            translation: Vec3::ZERO,
            rotation: Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)
                * Quat::from_rotation_z(0.35),
            scale: Vec3::ONE,
        },
        Celestial { offset: gas_offset },
    ));

    let moonlet_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.60, 0.55, 0.50),
        perceptual_roughness: 1.0,
        fog_enabled: false,
        ..default()
    });
    let moonlet_mesh_a = meshes.add(Sphere::new(70.0).mesh().ico(3).unwrap());
    let moonlet_mesh_b = meshes.add(Sphere::new(45.0).mesh().ico(3).unwrap());
    commands.spawn((
        Mesh3d(moonlet_mesh_a),
        MeshMaterial3d(moonlet_mat.clone()),
        Transform::default(),
        OrbitingMoon {
            offset: gas_offset,
            radius: 900.0,
            speed: 0.10,
            phase: 1.2,
        },
    ));
    commands.spawn((
        Mesh3d(moonlet_mesh_b),
        MeshMaterial3d(moonlet_mat),
        Transform::default(),
        OrbitingMoon {
            offset: gas_offset,
            radius: 1150.0,
            speed: -0.06,
            phase: 4.0,
        },
    ));

    let red_tex: Handle<Image> = server.load("textures/red_planet.png");
    let red_planet_mat = materials.add(StandardMaterial {
        base_color_texture: Some(red_tex),
        base_color: Color::srgb(0.95, 0.55, 0.42),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let red_planet_mesh = meshes.add(Sphere::new(160.0).mesh().ico(4).unwrap());
    commands.spawn((
        Mesh3d(red_planet_mesh),
        MeshMaterial3d(red_planet_mat),
        Transform::default(),
        Celestial {
            offset: Vec3::new(-4200.0, 2400.0, -3400.0),
        },
    ));

    let sun_disc_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(22.0, 15.0, 8.0, 1.0),
        fog_enabled: false,
        ..default()
    });
    let sun_disc_mesh = meshes.add(Sphere::new(55.0).mesh().ico(4).unwrap());
    commands.spawn((
        Mesh3d(sun_disc_mesh),
        MeshMaterial3d(sun_disc_mat.clone()),
        Transform::default(),
        SunDisc,
    ));

    let halo_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(1.05, 0.60, 0.28, 1.0),
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let halo_mesh = meshes.add(Sphere::new(150.0).mesh().ico(3).unwrap());
    commands.spawn((
        Mesh3d(halo_mesh),
        MeshMaterial3d(halo_mat),
        Transform::default(),
        SunHalo,
    ));

    let moon_tex: Handle<Image> = server.load("textures/moon.png");
    let moon_mat = materials.add(StandardMaterial {
        base_color_texture: Some(moon_tex),
        base_color: Color::srgb(1.0, 1.0, 1.05),
        unlit: true,
        fog_enabled: false,
        ..default()
    });
    let moon_mesh = meshes.add(Sphere::new(70.0).mesh().ico(4).unwrap());
    commands.spawn((
        Mesh3d(moon_mesh),
        MeshMaterial3d(moon_mat),
        Transform::default(),
        MoonDisc,
    ));

    let meteor_mesh = meshes.add(Cuboid::new(0.14, 0.14, 260.0));
    let meteor_mat = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::new(7.0, 7.0, 9.0, 1.0),
        fog_enabled: false,
        ..default()
    });
    commands.insert_resource(MeteorAssets {
        mesh: meteor_mesh,
        mat: meteor_mat,
    });
    commands.insert_resource(MeteorTimer(6.0));

    commands.insert_resource(SceneMaterials {
        sun_disc: sun_disc_mat,
        stars: star_mat,
    });

    let probe_white = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.5,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(3.0, 3.0, 3.0))),
        MeshMaterial3d(probe_white),
        Transform::from_xyz(0.0, 5.0, 0.0),
        LightProbe,
        Visibility::Hidden,
    ));
}

fn setup_light(mut commands: Commands) {
    commands.insert_resource(DirectionalLightShadowMap { size: 2048 });

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(sun_pal::HIGH.x, sun_pal::HIGH.y, sun_pal::HIGH.z),
            illuminance: sun_pal::LUX_NOON,
            shadow_maps_enabled: true,
            // Увеличенные bias'ы — иначе террейн сам себя
            // затеняет под углом 30–60°, сцена темнеет.
            shadow_depth_bias: 0.06,
            shadow_normal_bias: 1.2,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 0.5,
            maximum_distance: 250.0,
            first_cascade_far_bound: 20.0,
            overlap_proportion: 0.20,
            ..default()
        }
        .build(),
        Transform::default(),
        Sun,
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(moon_pal::COLOR.x, moon_pal::COLOR.y, moon_pal::COLOR.z),
            illuminance: 0.0,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default(),
        MoonLight,
    ));

    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(amb::DAY.x, amb::DAY.y, amb::DAY.z),
        brightness: amb::BRIGHTNESS_DAY,
        ..default()
    });
}

/// Создаёт облака из мешей, без изображений и внешних моделей.
fn setup_clouds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    const CLOUD_COUNT: usize = 70;
    const CLOUD_SPREAD: f32 = 3200.0;

    let mesh = meshes.add(Sphere::new(1.0).mesh().ico(2).unwrap());

    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.92, 0.86, 0.75, 0.48),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });

    commands.insert_resource(CloudMaterial(material.clone()));

    let mut seed = 0xC10D_452Bu32;

    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0
    };

    for i in 0..CLOUD_COUNT {
        let offset = Vec2::new(
            (random() * 2.0 - 1.0) * CLOUD_SPREAD,
            (random() * 2.0 - 1.0) * CLOUD_SPREAD,
        );

        let height = 850.0 + random() * 450.0;
        let width = 180.0 + random() * 300.0;
        let depth = 100.0 + random() * 170.0;
        let thickness = 22.0 + random() * 45.0;
        let speed = 3.0 + random() * 5.0;
        let rotation = random() * std::f32::consts::TAU;

        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Visibility::Hidden,
            Transform {
                translation: Vec3::new(offset.x, height, offset.y),
                rotation: Quat::from_rotation_y(rotation),
                scale: Vec3::new(width, thickness, depth),
            },
            CloudPatch {
                offset,
                height,
                speed,
                base_scale: Vec3::new(width, thickness, depth),
                coverage_rank: i as f32 / CLOUD_COUNT as f32,
            },
        ));
    }
}

/// Текущее визуальное состояние облачного слоя.
struct CloudTransition {
    coverage: f32,
    darkness: f32,
}
/// Перемещает облака и плавно подстраивает их под погоду.
fn update_clouds(
    time: Res<Time>,
    state: Res<LightingState>,
    weather: Option<Res<Weather>>,
    camera_q: Query<&Transform, (With<MainCamera>, Without<CloudPatch>)>,
    mut clouds: Query<(&CloudPatch, &mut Transform), Without<MainCamera>>,
    cloud_material: Res<CloudMaterial>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut transition: Local<Option<CloudTransition>>,
) {
    const CLOUD_SPREAD: f32 = 3200.0;
    const CLOUD_WIDTH: f32 = CLOUD_SPREAD * 2.0;

    let Ok(camera) = camera_q.single() else {
        return;
    };

    // Для ясной погоды оставляем небольшое количество облаков.
    let (target_coverage, target_darkness) = if let Some(weather) = weather {
        let intensity = weather.intensity.clamp(0.0, 1.0);

        match weather.kind {
            WeatherKind::Clear => (0.32, 0.0),
            WeatherKind::Cloudy => (0.55 + intensity * 0.20, 0.25 + intensity * 0.15),
            WeatherKind::Rain => (0.72 + intensity * 0.18, 0.40 + intensity * 0.20),
            WeatherKind::Storm => (0.85 + intensity * 0.15, 0.65 + intensity * 0.25),
            WeatherKind::Snow => (0.68 + intensity * 0.18, 0.30 + intensity * 0.15),
            WeatherKind::Fog => (0.55 + intensity * 0.15, 0.20 + intensity * 0.15),
        }
    } else {
        (0.32, 0.0)
    };

    // При первом запуске сразу используем текущую погоду.
    let transition = transition.get_or_insert(CloudTransition {
        coverage: target_coverage,
        darkness: target_darkness,
    });

    // Переход занимает несколько секунд и не зависит от частоты кадров.
    let blend = 1.0 - (-time.delta_secs() * 0.15).exp();
    transition.coverage += (target_coverage - transition.coverage) * blend;
    transition.darkness += (target_darkness - transition.darkness) * blend;

    let elapsed = time.elapsed_secs();

    for (cloud, mut transform) in &mut clouds {
        // Позиция внутри повторяющегося слоя в мировых координатах.
        let world_x = cloud.offset.x + elapsed * cloud.speed;
        let world_z = cloud.offset.y;

        // Выбираем копию облака, ближайшую к камере.
        let relative_x = (world_x - camera.translation.x + CLOUD_SPREAD)
            .rem_euclid(CLOUD_WIDTH)
            - CLOUD_SPREAD;

        let relative_z = (world_z - camera.translation.z + CLOUD_SPREAD)
            .rem_euclid(CLOUD_WIDTH)
            - CLOUD_SPREAD;

        transform.translation = Vec3::new(
            camera.translation.x + relative_x,
            camera.translation.y + cloud.height,
            camera.translation.z + relative_z,
        );

        // При смене погоды облака постепенно растут или уменьшаются.
        let coverage =
            ((transition.coverage - cloud.coverage_rank) / 0.12).clamp(0.0, 1.0);
        let coverage = coverage * coverage * (3.0 - 2.0 * coverage);

        // Уменьшаем облака рядом с краем, чтобы перенос через него
        // был менее заметен.
        let edge_distance =
            CLOUD_SPREAD - relative_x.abs().max(relative_z.abs());
        let edge = (edge_distance / 450.0).clamp(0.0, 1.0);
        let edge = edge * edge * (3.0 - 2.0 * edge);

        let visibility = coverage * edge;

        // Нулевой масштаб не используем: он вырождает transform.
        transform.scale = cloud.base_scale * visibility.max(0.001);
    }

    let daylight = state.daylight.clamp(0.0, 1.0);
    let night = Vec3::new(0.12, 0.14, 0.20);
    let day = Vec3::new(0.92, 0.86, 0.75);
    let storm_day = Vec3::new(0.42, 0.43, 0.45);
    let storm_night = Vec3::new(0.08, 0.09, 0.13);
    let clear_color = night.lerp(day, daylight);
    let dark_color = storm_night.lerp(storm_day, daylight);
    let mut color = clear_color.lerp(dark_color, transition.darkness);
    let horizon_light = state.low_sun
        * (state.daylight * 0.75 + state.twilight * 0.9).clamp(0.0, 1.0);
    let warm_color = Vec3::new(1.0, 0.58, 0.32);
    let warm_strength = horizon_light * (1.0 - transition.darkness * 0.75);

    color = color.lerp(warm_color, (warm_strength * 0.55).clamp(0.0, 1.0));

    let alpha = 0.18 + daylight * 0.30 + transition.darkness * 0.12;

    if let Some(mut material) = materials.get_mut(&cloud_material.0) {
        material.base_color = Color::srgba(
            color.x,
            color.y,
            color.z,
            alpha.clamp(0.0, 1.0),
        );
    }
}

fn setup_motes(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mote_mesh = meshes.add(Sphere::new(0.05).mesh().ico(1).unwrap());
    let mote_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.85, 0.55),
        emissive: LinearRgba::new(0.35, 0.28, 0.12, 1.0),
        perceptual_roughness: 1.0,
        ..default()
    });

    for i in 0..90 {
        let h = i as f32 * 0.61803398;
        let x = (h * 97.13).fract() * 50.0 - 25.0;
        let y = ((i as f32 * 0.377).fract()) * 18.0 + 1.0;
        let z = ((i as f32 * 0.871).fract()) * 50.0 - 25.0;

        commands.spawn((
            Mesh3d(mote_mesh.clone()),
            MeshMaterial3d(mote_mat.clone()),
            Transform::from_xyz(x, y, z),
            Mote,
        ));
    }
}

// ============================================================
// LIGHTING STATE
// ============================================================

fn compute_lighting_state(
    cycle: Res<DayNightCycle>,
    sun_dir: Res<SunDirection>,
    map: Res<WorldMap>,
    cam_q: Query<&Transform, With<MainCamera>>,
    mut state: ResMut<LightingState>,
    flags: Res<DebugLightingFlags>,
) {
    if flags.freeze_sun {
        return;
    }

    let dir = sun_dir.0;
    let h = dir.y.clamp(-1.0, 1.0);

    let daylight = smoothstep(-0.06, 0.12, h);
    let twilight = (1.0 - smoothstep(-0.14, 0.20, h)) * smoothstep(-0.24, -0.02, h);
    let low_sun = 1.0 - smoothstep(0.03, sun_pal::LOW_TOP, h.max(0.0));

    let altitude_t = smoothstep(0.02, sun_pal::LOW_TOP, h);
    let sun_color = sun_pal::HORIZON
        .lerp(sun_pal::LOW, (altitude_t * 2.0).min(1.0))
        .lerp(sun_pal::HIGH, altitude_t * altitude_t);
    let sun_illuminance = sun_pal::LUX_NOON * daylight;

    let moon_dir = -dir;
    let moon_strength = smoothstep(moon_pal::MIN_ALT, 0.30, -h);
    let moon_illuminance = moon_pal::LUX_MAX * moon_strength;

    let sky_zenith = sky_pal::ZENITH_NIGHT.lerp(sky_pal::ZENITH_DAY, daylight);
    let sky_horizon = sky_pal::HORIZON_NIGHT.lerp(sky_pal::HORIZON_DAY, daylight);
    let sky_below = sky_pal::BELOW_NIGHT.lerp(sky_pal::BELOW_DAY, daylight);

    let mut ambient_color = amb::NIGHT.lerp(amb::DAY, daylight);
    if twilight > 0.01 {
        ambient_color = ambient_color.lerp(amb::SUNSET, twilight * 0.65);
    }
    let ambient_brightness =
        amb::BRIGHTNESS_NIGHT + daylight * (amb::BRIGHTNESS_DAY - amb::BRIGHTNESS_NIGHT);

    let exposure_target_ev = exp::EV_NIGHT + (exp::EV_DAY - exp::EV_NIGHT) * daylight;

    let mut fog_color = fog_pal::NIGHT.lerp(fog_pal::DAY, daylight);
    let mut fog_density = fog_pal::BASE_DENSITY;

    if let Ok(cam) = cam_q.single() {
        let view_h = Vec2::new(cam.forward().x, cam.forward().z).normalize_or_zero();
        let sun_h = Vec2::new(dir.x, dir.z).normalize_or_zero();
        let align = view_h.dot(sun_h);

        if align > 0.0 {
            fog_color = fog_color.lerp(fog_pal::SUNSET, align * twilight * 0.85);
        }

        let ground_e = map.sample(cam.translation.x, cam.translation.z).elevation;
        let alt = cam.translation.y - ground_e;
        let low = (1.0 - (alt / fog_pal::LOW_ALT_RANGE).clamp(0.0, 1.0)).max(0.0);
        fog_density *= 1.0 + low * fog_pal::LOW_ALT_BOOST;
    }

    state.sun_dir = dir;
    state.sun_altitude = h;
    state.time_hours = cycle.time * 24.0;
    state.daylight = daylight;
    state.twilight = twilight;
    state.low_sun = low_sun;
    state.sun_color = sun_color;
    state.sun_illuminance = sun_illuminance;
    state.moon_dir = moon_dir;
    state.moon_color = moon_pal::COLOR;
    state.moon_illuminance = moon_illuminance;
    state.sky_zenith = sky_zenith;
    state.sky_horizon = sky_horizon;
    state.sky_below = sky_below;
    state.sky_sun_glow = sky_pal::SUN_GLOW;
    state.sky_twilight = sky_pal::TWILIGHT_BAND;
    state.ambient_color = ambient_color;
    state.ambient_brightness = ambient_brightness;
    state.exposure_target_ev = exposure_target_ev;
    state.fog_color = fog_color;
    state.fog_density = fog_density;
}

// ============================================================
// APPLY: SUN / MOON / AMBIENT
// ============================================================

fn rotation_from_light_dir(dir_to_sun: Vec3, inverted: bool) -> Quat {
    let dir = if inverted {
        dir_to_sun.normalize_or_zero()
    } else {
        -dir_to_sun.normalize_or_zero()
    };
    let up = if dir.dot(Vec3::Y).abs() > 0.98 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    Transform::default().looking_to(dir, up).rotation
}

fn apply_primary_light(
    state: Res<LightingState>,
    settings: Res<GraphicsSettings>,
    flags: Res<DebugLightingFlags>,
    mut q: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
) {
    let Ok((mut light, mut transform)) = q.single_mut() else {
        return;
    };
    light.color = Color::srgb(state.sun_color.x, state.sun_color.y, state.sun_color.z);
    light.illuminance = state.sun_illuminance;

    let shadows_allowed = flags.shadows_on && settings.shadows != ShadowQuality::Off;
    light.shadow_maps_enabled = shadows_allowed && state.daylight > 0.02;

    transform.rotation = rotation_from_light_dir(state.sun_dir, flags.sun_inverted);
}

fn apply_secondary_light(
    state: Res<LightingState>,
    flags: Res<DebugLightingFlags>,
    mut q: Query<(&mut DirectionalLight, &mut Transform), With<MoonLight>>,
) {
    let Ok((mut light, mut transform)) = q.single_mut() else {
        return;
    };
    light.color = Color::srgb(state.moon_color.x, state.moon_color.y, state.moon_color.z);
    light.illuminance = state.moon_illuminance;
    light.shadow_maps_enabled = false;
    transform.rotation = rotation_from_light_dir(state.moon_dir, flags.sun_inverted);
}

fn apply_ambient(
    state: Res<LightingState>,
    flags: Res<DebugLightingFlags>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    if !flags.ambient_on {
        ambient.brightness = 0.0;
        return;
    }
    ambient.color = Color::srgb(
        state.ambient_color.x,
        state.ambient_color.y,
        state.ambient_color.z,
    );
    ambient.brightness = state.ambient_brightness;
}

// ============================================================
// APPLY: EXPOSURE
// ============================================================

fn apply_exposure(
    time: Res<Time>,
    state: Res<LightingState>,
    underwater: Res<UnderwaterState>,
    mut exp_state: ResMut<ExposureState>,
    mut q: Query<&mut Exposure, With<MainCamera>>,
) {
    let mut target = state.exposure_target_ev;

    if underwater.active {
        target -= exp::UW_BOOST + (underwater.depth / 15.0).clamp(0.0, 1.0) * 0.7;
    }

    let dt = time.delta_secs();
    let alpha = 1.0 - (-dt * exp_state.speed).exp();
    exp_state.current_ev += (target - exp_state.current_ev) * alpha;

    if let Ok(mut exp) = q.single_mut() {
        *exp = exposure_ev100(exp_state.current_ev);
    }
}

// ============================================================
// APPLY: ATMOSPHERE
// ============================================================

fn apply_atmosphere(
    state: Res<LightingState>,
    settings: Res<GraphicsSettings>,
    flags: Res<DebugLightingFlags>,
    fog_far: Res<FogFar>,
    fog_enabled: Res<FogEnabled>,
    underwater: Res<UnderwaterState>,
    mut fog_q: Query<&mut DistanceFog, With<MainCamera>>,
    mut clear_color: ResMut<ClearColor>,
) {
    if underwater.active {
        let depth = underwater.depth;
        let shallow = match underwater.kind {
            crate::world::WaterKind::Ocean => water_pal::SHALLOW_OCEAN,
            crate::world::WaterKind::Lake => water_pal::SHALLOW_LAKE,
            _ => water_pal::SHALLOW_RIVER,
        };
        let shallow_v = Vec3::new(shallow.0, shallow.1, shallow.2);
        let deep_v = Vec3::new(water_pal::DEEP.0, water_pal::DEEP.1, water_pal::DEEP.2);
        let df = (depth / 22.0).clamp(0.0, 1.0);
        let uw_col = shallow_v.lerp(deep_v, df);

        let vis_m = water_pal::VIS_SURFACE + (water_pal::VIS_DEEP - water_pal::VIS_SURFACE) * df;
        if let Ok(mut fog) = fog_q.single_mut() {
            fog.color = Color::srgb(uw_col.x, uw_col.y, uw_col.z);
            fog.falloff = FogFalloff::Exponential {
                density: 1.0 / vis_m.max(3.0),
            };
        }
        clear_color.0 = Color::srgb(uw_col.x * 0.8, uw_col.y * 0.8, uw_col.z * 0.8);
        return;
    }

    if let Ok(mut fog) = fog_q.single_mut() {
        fog.color = Color::srgb(state.fog_color.x, state.fog_color.y, state.fog_color.z);
        let density = if flags.fog_on && fog_enabled.0 && settings.fog {
            let horizon_hint = 1.0 / fog_far.0.max(50.0);
            state.fog_density.max(horizon_hint * 0.5)
        } else {
            1.0e-9
        };
        fog.falloff = FogFalloff::Exponential { density };
    }

    clear_color.0 = Color::srgb(
        state.fog_color.x * 0.55,
        state.fog_color.y * 0.55,
        state.fog_color.z * 0.55,
    );
}

// ============================================================
// APPLY: SKY
// ============================================================

fn apply_sky_dome(
    state: Res<LightingState>,
    sky: Res<SkyDome>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut last_sky: Local<Option<(Vec3, Vec3, Vec3, Vec3, Vec3, Vec3, f32)>>,
) {
    let current_sky = (
        state.sun_dir,
        state.sky_zenith,
        state.sky_horizon,
        state.sky_below,
        state.sky_sun_glow,
        state.sky_twilight,
        state.twilight,
    );

    if last_sky.as_ref() == Some(&current_sky) {
        return;
    }

    let colors: Vec<[f32; 4]> = sky
        .dirs
        .iter()
        .map(|dir| sky_color_from_state(*dir, &state))
        .collect();

    if let Some(mut mesh) = meshes.get_mut(&sky.mesh) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        *last_sky = Some(current_sky);
    }
}

fn apply_sky_materials(
    time: Res<Time>,
    state: Res<LightingState>,
    weather: Option<Res<Weather>>,
    scene_mats: Res<SceneMaterials>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut star_visibility: Local<Option<f32>>,
) {
    let intensity = weather
        .as_ref()
        .map(|weather| weather.intensity.clamp(0.0, 1.0))
        .unwrap_or(0.0);

    let cloud_cover = match weather.as_ref().map(|weather| weather.kind) {
        Some(WeatherKind::Clear) | None => 0.0,
        Some(WeatherKind::Cloudy) => 0.35 + intensity * 0.30,
        Some(WeatherKind::Rain) => 0.55 + intensity * 0.30,
        Some(WeatherKind::Storm) => 0.75 + intensity * 0.25,
        Some(WeatherKind::Snow) => 0.50 + intensity * 0.30,
        Some(WeatherKind::Fog) => 0.45 + intensity * 0.35,
    };

    let night_visibility =
        1.0 - smoothstep(-0.05, 0.10, state.sun_altitude);

    let target_visibility = night_visibility * (1.0 - cloud_cover);

    // При первом запуске сразу устанавливаем видимость текущей погоды.
    let visibility = star_visibility.get_or_insert(target_visibility);

    // Плавность примерно соответствует переходу облаков.
    let blend = 1.0 - (-time.delta_secs() * 0.15).exp();
    *visibility += (target_visibility - *visibility) * blend;

    if let Some(mut mat) = materials.get_mut(&scene_mats.stars) {
        mat.base_color = Color::srgba(
            1.0,
            1.0,
            1.0,
            (*visibility).clamp(0.0, 1.0),
        );
    }

    let horizon = 1.0 - smoothstep(0.0, 0.30, state.sun_altitude.abs());

    if let Some(mut mat) = materials.get_mut(&scene_mats.sun_disc) {
        let white = Vec3::new(22.0, 15.0, 8.0);
        let orange = Vec3::new(30.0, 9.0, 2.0);
        let color = white.lerp(orange, horizon);

        mat.emissive = LinearRgba::new(color.x, color.y, color.z, 1.0);
    }
}

// ============================================================
// APPLY: TERRAIN DEBUG
// ============================================================

fn apply_terrain_debug(
    flags: Res<DebugLightingFlags>,
    mats: Option<Res<TerrainMaterials>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !flags.is_changed() {
        return;
    }
    let Some(mats) = mats else { return };
    let Some(mut m) = materials.get_mut(&mats.dry) else {
        return;
    };

    if flags.terrain_white {
        m.base_color = Color::WHITE;
        m.base_color_texture = None;
        m.normal_map_texture = None;
        m.perceptual_roughness = 0.8;
    } else {
        m.base_color = Color::WHITE;
        m.base_color_texture = None;
        m.normal_map_texture = None;
        m.perceptual_roughness = 0.94;
    }
}

// ============================================================
// PROBE
// ============================================================

fn light_probe_follow(
    flags: Res<DebugLightingFlags>,
    player_q: Query<&Transform, (With<Player>, Without<LightProbe>)>,
    mut probe_q: Query<(&mut Transform, &mut Visibility), With<LightProbe>>,
) {
    let Ok(pt) = player_q.single() else { return };
    let Ok((mut tr, mut vis)) = probe_q.single_mut() else {
        return;
    };

    if flags.probe_visible {
        tr.translation = pt.translation + Vec3::new(3.0, 3.0, 0.0);
        *vis = Visibility::Inherited;
    } else {
        *vis = Visibility::Hidden;
    }
}

// ============================================================
// CELESTIAL
// ============================================================

fn celestial_follow_camera(
    time: Res<Time>,
    cam_q: Query<&Transform, With<MainCamera>>,
    mut sky_q: Query<&mut Transform, (With<SkySphere>, Without<MainCamera>)>,
    mut star_q: Query<&mut Transform, (With<StarSphere>, Without<SkySphere>, Without<MainCamera>)>,
    mut cel_q: Query<
        (&Celestial, &mut Transform),
        (Without<MainCamera>, Without<SkySphere>, Without<StarSphere>),
    >,
) {
    let Ok(cam) = cam_q.single() else { return };
    let dt = time.delta_secs();

    if let Ok(mut sky) = sky_q.single_mut() {
        sky.translation = cam.translation;
    }
    if let Ok(mut stars) = star_q.single_mut() {
        stars.translation = cam.translation;
        stars.rotation *= Quat::from_rotation_y(STAR_ROT_SPEED * dt);
    }
    for (c, mut t) in cel_q.iter_mut() {
        t.translation = cam.translation + c.offset;
    }
}

fn orbit_moons(
    time: Res<Time>,
    cam_q: Query<&Transform, (With<MainCamera>, Without<OrbitingMoon>)>,
    mut q: Query<(&OrbitingMoon, &mut Transform), Without<MainCamera>>,
) {
    let Ok(cam) = cam_q.single() else { return };
    let t = time.elapsed_secs();
    for (om, mut tr) in q.iter_mut() {
        let a = om.phase + t * om.speed;
        let local = Vec3::new(
            a.cos() * om.radius,
            (a * 0.9).sin() * om.radius * 0.25,
            a.sin() * om.radius,
        );
        tr.translation = cam.translation + om.offset + local;
    }
}

fn update_celestial_discs(
    state: Res<LightingState>,
    cam_q: Query<&Transform, With<MainCamera>>,
    mut sun_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<SunDisc>,
            Without<MoonDisc>,
            Without<SunHalo>,
            Without<MainCamera>,
        ),
    >,
    mut halo_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<SunHalo>,
            Without<SunDisc>,
            Without<MoonDisc>,
            Without<MainCamera>,
        ),
    >,
    mut moon_q: Query<
        (&mut Transform, &mut Visibility),
        (
            With<MoonDisc>,
            Without<SunDisc>,
            Without<SunHalo>,
            Without<MainCamera>,
        ),
    >,
) {
    let Ok(cam) = cam_q.single() else { return };
    let dir = state.sun_dir;

    if let Ok((mut t, mut vis)) = sun_q.single_mut() {
        t.translation = cam.translation + dir * CELESTIAL_DISC_DIST;
        *vis = if dir.y > -0.02 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok((mut t, mut vis)) = halo_q.single_mut() {
        t.translation = cam.translation + dir * (CELESTIAL_DISC_DIST - 200.0);
        *vis = Visibility::Hidden;
    }
    if let Ok((mut t, mut vis)) = moon_q.single_mut() {
        t.translation = cam.translation - dir * CELESTIAL_DISC_DIST;
        *vis = if dir.y < 0.1 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

// ============================================================
// МЕТЕОРЫ / ПЫЛИНКИ
// ============================================================

fn update_meteors(
    time: Res<Time>,
    state: Res<LightingState>,
    assets: Res<MeteorAssets>,
    mut timer: ResMut<MeteorTimer>,
    mut commands: Commands,
    cam_q: Query<&Transform, (With<MainCamera>, Without<Meteor>)>,
    mut q: Query<(Entity, &mut Transform, &mut Meteor), Without<MainCamera>>,
) {
    let dt = time.delta_secs();
    let mut to_despawn: Vec<Entity> = Vec::new();
    for (e, mut t, mut m) in q.iter_mut() {
        t.translation += m.velocity * dt;
        m.ttl -= dt;
        if m.ttl <= 0.0 {
            to_despawn.push(e);
        }
    }
    for e in to_despawn {
        let _ = commands.entity(e).try_despawn();
    }

    timer.0 -= dt;
    if timer.0 > 0.0 {
        return;
    }
    timer.0 = 4.0 + (time.elapsed_secs().sin() * 0.5 + 0.5) * 8.0;

    if state.sun_altitude > -0.08 {
        return;
    }
    let Ok(cam) = cam_q.single() else { return };

    let t = time.elapsed_secs();
    let a1 = (t * 1.7).sin() * 0.5 + 0.5;
    let a2 = (t * 2.3 + 1.0).sin() * 0.5 + 0.5;
    let start_dir = Vec3::new(a1.cos(), 0.55 + a2 * 0.3, a1.sin()).normalize();
    let start = cam.translation + start_dir * 5500.0;
    let b = a2 * std::f32::consts::TAU;
    let v_dir = Vec3::new(b.cos(), -0.22, b.sin()).normalize();
    let velocity = v_dir * 2400.0;

    commands.spawn((
        Mesh3d(assets.mesh.clone()),
        MeshMaterial3d(assets.mat.clone()),
        Transform::from_translation(start).looking_at(start + velocity, Vec3::Y),
        Meteor { velocity, ttl: 1.6 },
    ));
}

fn update_motes(
    time: Res<Time>,
    wind: Option<Res<Wind>>,
    player_q: Query<&Transform, (With<Player>, Without<Mote>)>,
    mut q: Query<&mut Transform, (With<Mote>, Without<Player>)>,
) {
    let Ok(pt) = player_q.single() else { return };
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let wind_strength = wind.map(|w| w.strength).unwrap_or(1.0);

    for (i, mut tr) in q.iter_mut().enumerate() {
        tr.translation.x += (0.4 + 0.8 * wind_strength) * dt;
        tr.translation.y += (t * 0.7 + i as f32 * 1.7).sin() * 0.35 * dt;
        tr.translation.z += (t * 0.5 + i as f32 * 0.9).sin() * 0.3 * dt;

        let dx = tr.translation.x - pt.translation.x;
        if dx > 25.0 {
            tr.translation.x -= 50.0;
        } else if dx < -25.0 {
            tr.translation.x += 50.0;
        }
        let dz = tr.translation.z - pt.translation.z;
        if dz > 25.0 {
            tr.translation.z -= 50.0;
        } else if dz < -25.0 {
            tr.translation.z += 50.0;
        }
        let dy = tr.translation.y - pt.translation.y;
        if dy > 10.0 {
            tr.translation.y -= 20.0;
        } else if dy < -10.0 {
            tr.translation.y += 20.0;
        }
    }
}

// ============================================================
// DEBUG HOTKEYS
// ============================================================

fn debug_lighting_hotkeys(keys: Res<ButtonInput<KeyCode>>, mut flags: ResMut<DebugLightingFlags>) {
    if keys.just_pressed(KeyCode::F6) {
        flags.ambient_on = !flags.ambient_on;
        info!(target: "ip::light", "Ambient: {}", if flags.ambient_on { "ON" } else { "OFF" });
    }
    if keys.just_pressed(KeyCode::F7) {
        flags.shadows_on = !flags.shadows_on;
        info!(target: "ip::light", "Shadows: {}", if flags.shadows_on { "ON" } else { "OFF" });
    }
    if keys.just_pressed(KeyCode::F8) {
        flags.fog_on = !flags.fog_on;
        info!(target: "ip::light", "Fog: {}", if flags.fog_on { "ON" } else { "OFF" });
    }
    if keys.just_pressed(KeyCode::F13) {
        flags.ssao_on = !flags.ssao_on;
        info!(target: "ip::light", "SSAO: {}", if flags.ssao_on { "ON" } else { "OFF" });
    }
    if keys.just_pressed(KeyCode::F10) {
        flags.freeze_sun = !flags.freeze_sun;
        info!(target: "ip::light", "Freeze sun: {}", if flags.freeze_sun { "ON" } else { "OFF" });
    }
    if keys.just_pressed(KeyCode::F11) {
        flags.terrain_white = !flags.terrain_white;
        info!(
            target: "ip::light",
            "Terrain material: {}",
            if flags.terrain_white { "WHITE" } else { "production" }
        );
    }
    if keys.just_pressed(KeyCode::F12) {
        flags.sun_inverted = !flags.sun_inverted;
        info!(
            target: "ip::light",
            "Sun direction: {}",
            if flags.sun_inverted { "INVERTED (up!)" } else { "correct (down)" }
        );
    }
    if keys.just_pressed(KeyCode::F14) {
        flags.probe_visible = !flags.probe_visible;
        info!(
            target: "ip::light",
            "Light probe: {}",
            if flags.probe_visible { "VISIBLE" } else { "hidden" }
        );
    }
}

// ============================================================
// APPLY: SSAO
// ============================================================

fn apply_ssao_flag(
    flags: Res<DebugLightingFlags>,
    settings: Res<GraphicsSettings>,
    cam_q: Query<Entity, With<MainCamera>>,
    mut commands: Commands,
) {
    if !flags.is_changed() && !settings.is_changed() {
        return;
    }
    let Ok(cam_e) = cam_q.single() else { return };
    if flags.ssao_on && settings.ssao {
        commands
            .entity(cam_e)
            .insert(bevy::pbr::ScreenSpaceAmbientOcclusion {
                quality_level: bevy::pbr::ScreenSpaceAmbientOcclusionQualityLevel::Low,
                ..default()
            });
    } else {
        commands
            .entity(cam_e)
            .remove::<bevy::pbr::ScreenSpaceAmbientOcclusion>();
    }
}

// ============================================================
// ПЛАГИН
// ============================================================

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightingState>()
            .init_resource::<ExposureState>()
            .init_resource::<DebugLightingFlags>();

        app.configure_sets(
            Update,
            (
                CameraOrderSet::AfterCameraFollow,
                DayNightSet,
                SceneSet::Celestial,
                SceneSet::LightingState,
                SceneSet::Lighting,
                SceneSet::Atmosphere,
            )
                .chain_weak(),
        );

        app.add_systems(
            Update,
            (
                celestial_follow_camera,
                orbit_moons,
                update_celestial_discs,
                update_meteors,
                update_motes,
            )
                .in_set(SceneSet::Celestial)
                .run_if(in_state(GameState::Playing)),
        );

        app.add_systems(
            Update,
            compute_lighting_state
                .in_set(SceneSet::LightingState)
                .run_if(in_state(GameState::Playing)),
        );

        app.add_systems(
            Update,
            (
                debug_lighting_hotkeys,
                apply_primary_light,
                apply_secondary_light,
                apply_ambient,
                apply_exposure,
                apply_sky_materials,
                apply_terrain_debug,
                apply_ssao_flag,
                light_probe_follow,
            )
                .chain()
                .in_set(SceneSet::Lighting)
                .run_if(in_state(GameState::Playing)),
        );

        app.add_systems(
            Update,
            (apply_sky_dome, apply_atmosphere, update_clouds)
                .in_set(SceneSet::Atmosphere)
                .run_if(in_state(GameState::Playing)),
        );

        app.add_systems(
            Startup,
            (
                setup_skybox_and_celestial,
                setup_light,
                setup_motes,
                setup_clouds,
            ),
        );
    }
}
