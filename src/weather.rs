//! Погода и сезоны Kepler-442b.
//!
//! Частицы и overcast-тон — согласованы с `graphics::palette::weather`.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::PrimitiveTopology;

use crate::graphics::palette::weather as wpal;
use crate::player::Player;
use crate::scene::{LightingState, SceneSet};
use crate::state::GameState;
use crate::world::{Biome, WorldMap};

// ==================== ТИПЫ ====================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Rain,
    Storm,
    Snow,
    Fog,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(&self) -> &'static str {
        match self {
            Season::Spring => "Весна",
            Season::Summer => "Лето",
            Season::Autumn => "Осень",
            Season::Winter => "Зима",
        }
    }
    pub fn temp_offset(&self) -> f32 {
        match self {
            Season::Spring => 0.0,
            Season::Summer => 6.0,
            Season::Autumn => -3.0,
            Season::Winter => -12.0,
        }
    }
    pub fn next(self) -> Self {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }
}

#[derive(Resource, Debug)]
pub struct Weather {
    pub kind: WeatherKind,
    pub intensity: f32,
    pub time_left: f32,
    pub season: Season,
    pub season_time: f32,
}

impl Default for Weather {
    fn default() -> Self {
        Self {
            kind: WeatherKind::Clear,
            intensity: 0.0,
            time_left: 180.0,
            season: Season::Summer,
            season_time: 0.0,
        }
    }
}

#[derive(Resource, Default)]
pub struct WeatherRng(pub u32);

impl WeatherRng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.0 >> 8) & 0xFFFFFF) as f32 / 16_777_216.0
    }
}

// ==================== ЧАСТИЦЫ ====================

#[derive(Component)]
struct WeatherParticle {
    velocity: Vec3,
    life: f32,
    #[allow(dead_code)]
    max_life: f32,
}

#[derive(Resource)]
struct WeatherParticleAssets {
    rain_mesh: Handle<Mesh>,
    snow_mesh: Handle<Mesh>,
    rain_mat: Handle<StandardMaterial>,
    snow_mat: Handle<StandardMaterial>,
}

const PARTICLE_RADIUS: f32 = 22.0;
const PARTICLE_HEIGHT: f32 = 18.0;
const MAX_PARTICLES: usize = 220;

fn setup_weather_particles(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let rain_mesh = meshes.add(build_streak_mesh(0.02, 0.55));
    let snow_mesh = meshes.add(build_streak_mesh(0.06, 0.06));

    let rain_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(wpal::RAIN.x, wpal::RAIN.y, wpal::RAIN.z, 0.55),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });
    let snow_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(wpal::SNOW.x, wpal::SNOW.y, wpal::SNOW.z, 0.88),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        fog_enabled: false,
        ..default()
    });

    commands.insert_resource(WeatherParticleAssets {
        rain_mesh,
        snow_mesh,
        rain_mat,
        snow_mat,
    });
}

fn build_streak_mesh(half_w: f32, half_h: f32) -> Mesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();

    for plane in 0..2u32 {
        let rot = Quat::from_rotation_y(plane as f32 * std::f32::consts::FRAC_PI_2);
        let base = positions.len() as u32;
        let corners = [
            Vec3::new(-half_w, -half_h, 0.0),
            Vec3::new(half_w, -half_h, 0.0),
            Vec3::new(half_w, half_h, 0.0),
            Vec3::new(-half_w, half_h, 0.0),
        ];
        for c in corners {
            let v = rot * c;
            positions.push([v.x, v.y, v.z]);
            normals.push([0.0, 1.0, 0.0]);
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    m.insert_indices(Indices::U32(indices));
    m
}

// ==================== ЦИКЛ ПОГОДЫ ====================

const WEATHER_MIN_DUR: f32 = 45.0;
const WEATHER_MAX_DUR: f32 = 240.0;
const SEASON_DURATION_SECS: f32 = 60.0 * 300.0;

fn weather_cycle(
    time: Res<Time>,
    mut weather: ResMut<Weather>,
    mut rng: ResMut<WeatherRng>,
    map: Res<WorldMap>,
    player_q: Query<&Transform, With<Player>>,
) {
    let dt = time.delta_secs();

    weather.season_time += dt / SEASON_DURATION_SECS;
    if weather.season_time >= 1.0 {
        weather.season_time -= 1.0;
        weather.season = weather.season.next();
        info!(target: "ip::weather", "Сезон: {:?}", weather.season);
    }

    weather.time_left -= dt;
    if weather.time_left > 0.0 {
        return;
    }

    let Ok(pt) = player_q.single() else { return };
    let s = map.sample(pt.translation.x, pt.translation.z);

    weather.kind = pick_weather(&s.biome, s.temperature, weather.season, &mut rng);
    weather.intensity = 0.35 + rng.next() * 0.65;
    weather.time_left = WEATHER_MIN_DUR + rng.next() * (WEATHER_MAX_DUR - WEATHER_MIN_DUR);

    info!(
        target: "ip::weather",
        "Погода: {:?} (инт.{:.2}, {:.0}с)",
        weather.kind, weather.intensity, weather.time_left,
    );
}

fn pick_weather(biome: &Biome, temp: f32, season: Season, rng: &mut WeatherRng) -> WeatherKind {
    if temp < 0.0 {
        return match rng.next() {
            x if x < 0.55 => WeatherKind::Snow,
            x if x < 0.80 => WeatherKind::Cloudy,
            _ => WeatherKind::Clear,
        };
    }

    let (p_clear, p_cloudy, p_rain, p_storm, p_fog): (f32, f32, f32, f32, f32) = match biome {
        Biome::Desert | Biome::Canyon => (0.65, 0.25, 0.05, 0.0, 0.05),
        Biome::Rainforest | Biome::Swamp => (0.10, 0.25, 0.45, 0.15, 0.05),
        Biome::Forest | Biome::Taiga => (0.25, 0.30, 0.30, 0.05, 0.10),
        Biome::Ocean | Biome::Beach => (0.30, 0.35, 0.25, 0.05, 0.05),
        Biome::Mountain | Biome::SnowPeaks => (0.20, 0.40, 0.15, 0.10, 0.15),
        _ => (0.40, 0.35, 0.20, 0.02, 0.03),
    };

    let (p_rain_adj, p_fog_adj): (f32, f32) = match season {
        Season::Spring => (0.15, 0.05),
        Season::Summer => (-0.05, -0.03),
        Season::Autumn => (0.10, 0.05),
        Season::Winter => (0.0, 0.05),
    };

    let p_rain = (p_rain + p_rain_adj).max(0.0);
    let p_fog = (p_fog + p_fog_adj).max(0.0);

    let sum = p_clear + p_cloudy + p_rain + p_storm + p_fog;
    let (pc, pcl, pr, ps, pf) = (
        p_clear / sum,
        p_cloudy / sum,
        p_rain / sum,
        p_storm / sum,
        p_fog / sum,
    );

    let r = rng.next();
    let mut acc = pc;
    if r < acc {
        return WeatherKind::Clear;
    }
    acc += pcl;
    if r < acc {
        return WeatherKind::Cloudy;
    }
    acc += pr;
    if r < acc {
        return WeatherKind::Rain;
    }
    acc += ps;
    if r < acc {
        return WeatherKind::Storm;
    }
    let _ = pf;
    WeatherKind::Fog
}

// ==================== ВЛИЯНИЕ НА ОСВЕЩЕНИЕ ====================

fn apply_weather_to_lighting(
    time: Res<Time>,
    weather: Res<Weather>,
    flags: Res<crate::scene::DebugLightingFlags>,
    mut state: ResMut<LightingState>,
    mut transition: Local<Option<(f32, f32)>>,
) {
    // Пока освещение заморожено, не изменяем уже рассчитанное состояние.
    if flags.freeze_sun {
        return;
    }

    let intensity = weather.intensity.clamp(0.0, 1.0).max(0.3);

    let target_overcast = match weather.kind {
        WeatherKind::Clear => 0.0,
        WeatherKind::Cloudy => 0.35,
        WeatherKind::Rain => 0.65,
        WeatherKind::Snow => 0.55,
        WeatherKind::Storm => 0.85,
        WeatherKind::Fog => 0.55,
    } * intensity;

    let target_fog = match weather.kind {
        WeatherKind::Fog => 4.0,
        WeatherKind::Rain => 1.8,
        WeatherKind::Storm => 2.4,
        WeatherKind::Snow => 2.0,
        WeatherKind::Cloudy => 1.2,
        WeatherKind::Clear => 1.0,
    };

    // При первом запуске берём текущую погоду без перехода.
    let current = transition.get_or_insert((target_overcast, target_fog));

    // Скорость близка к скорости перехода облаков.
    let blend = 1.0 - (-time.delta_secs() * 0.15).exp();
    current.0 += (target_overcast - current.0) * blend;
    current.1 += (target_fog - current.1) * blend;

    let overcast = current.0;
    let fog_multiplier = current.1;

    state.sun_illuminance *= 1.0 - overcast * 0.65;

    // Ночью пасмурное небо темнее дневного.
    let daylight = state.daylight.clamp(0.0, 1.0);
    let overcast_brightness = 0.12 + daylight * 0.88;

    let overcast_zenith = wpal::OVERCAST_ZENITH * overcast_brightness;
    let overcast_horizon = wpal::OVERCAST_HORIZON * overcast_brightness;

    state.sky_zenith = state.sky_zenith.lerp(overcast_zenith, overcast);
    state.sky_horizon = state.sky_horizon.lerp(overcast_horizon, overcast);

    state.ambient_brightness *= 1.0 + overcast * 0.55;
    state.fog_density *= fog_multiplier;
}

// ==================== ВЛИЯНИЕ НА ТЕМПЕРАТУРУ ====================

fn apply_season_to_world(weather: Res<Weather>, mut map: ResMut<WorldMap>) {
    let target = weather.season.temp_offset();
    if (map.season_temp_offset - target).abs() < 0.01 {
        return;
    }
    map.season_temp_offset = target;
}

// ==================== ЧАСТИЦЫ ====================

fn spawn_weather_particles(
    mut commands: Commands,
    time: Res<Time>,
    weather: Res<Weather>,
    assets: Option<Res<WeatherParticleAssets>>,
    player_q: Query<&Transform, (With<Player>, Without<WeatherParticle>)>,
    particles_q: Query<(), With<WeatherParticle>>,
    mut rng: ResMut<WeatherRng>,
    mut spawn_accum: Local<f32>,
) {
    let Some(assets) = assets else { return };
    let Ok(pt) = player_q.single() else { return };
    let p = pt.translation;

    let mut live = particles_q.iter().count();

    let (mesh, mat, vel_y, life, spawn_rate) = match weather.kind {
        WeatherKind::Rain => (
            assets.rain_mesh.clone(),
            assets.rain_mat.clone(),
            -22.0,
            1.2,
            120.0 * weather.intensity,
        ),
        WeatherKind::Storm => (
            assets.rain_mesh.clone(),
            assets.rain_mat.clone(),
            -28.0,
            1.0,
            180.0 * weather.intensity,
        ),
        WeatherKind::Snow => (
            assets.snow_mesh.clone(),
            assets.snow_mat.clone(),
            -2.5,
            6.0,
            60.0 * weather.intensity,
        ),
        _ => return,
    };

    *spawn_accum += spawn_rate * time.delta_secs();
    let to_spawn = *spawn_accum as usize;
    *spawn_accum -= to_spawn as f32;

    for _ in 0..to_spawn.min(40) {
        if live >= MAX_PARTICLES {
            break;
        }
        live += 1;

        let ang = rng.next() * std::f32::consts::TAU;
        let r = rng.next().sqrt() * PARTICLE_RADIUS;
        let x = p.x + ang.cos() * r;
        let z = p.z + ang.sin() * r;
        let y = p.y + PARTICLE_HEIGHT * (0.6 + rng.next() * 0.4);

        let wind_x = 1.5 * weather.intensity;
        let wind_z = 0.7 * weather.intensity;

        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_xyz(x, y, z),
            WeatherParticle {
                velocity: Vec3::new(wind_x, vel_y, wind_z),
                life,
                max_life: life,
            },
            Visibility::default(),
        ));
    }
}

fn update_weather_particles(
    mut commands: Commands,
    time: Res<Time>,
    player_q: Query<&Transform, (With<Player>, Without<WeatherParticle>)>,
    mut q: Query<(Entity, &mut Transform, &mut WeatherParticle), Without<Player>>,
) {
    let Ok(pt) = player_q.single() else { return };
    let dt = time.delta_secs();
    let p = pt.translation;

    for (e, mut tr, mut part) in q.iter_mut() {
        tr.translation += part.velocity * dt;
        part.life -= dt;

        let dx = tr.translation.x - p.x;
        let dz = tr.translation.z - p.z;
        if part.life <= 0.0
            || dx * dx + dz * dz > (PARTICLE_RADIUS * 1.4).powi(2)
            || tr.translation.y < p.y - 4.0
        {
            let _ = commands.entity(e).try_despawn();
        }
    }
}

// ==================== HUD-ПОДСКАЗКА ====================

#[derive(Resource, Default)]
pub struct WeatherInfo(pub String);

fn update_weather_info(weather: Res<Weather>, mut info: ResMut<WeatherInfo>) {
    if !weather.is_changed() {
        return;
    }
    let wk = match weather.kind {
        WeatherKind::Clear => "Ясно",
        WeatherKind::Cloudy => "Облачно",
        WeatherKind::Rain => "Дождь",
        WeatherKind::Storm => "Гроза",
        WeatherKind::Snow => "Снег",
        WeatherKind::Fog => "Туман",
    };
    info.0 = format!("{} · {}", weather.season.name(), wk);
}

// ==================== ПЛАГИН ====================

pub struct WeatherPlugin;

impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Weather>()
            .init_resource::<WeatherRng>()
            .init_resource::<WeatherInfo>()
            .add_systems(
                Startup,
                (setup_weather_particles, |mut rng: ResMut<WeatherRng>| {
                    rng.0 = 0xDEAD_BEEF;
                }),
            )
            .add_systems(
                Update,
                (
                    weather_cycle,
                    apply_season_to_world,
                    apply_weather_to_lighting
                        .after(weather_cycle)
                        .after(SceneSet::LightingState)
                        .before(SceneSet::Lighting),
                    spawn_weather_particles,
                    update_weather_particles,
                    update_weather_info,
                )
                    .run_if(in_state(GameState::Playing)),
            );
    }
}