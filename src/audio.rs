//! Эмбиент-слои + SFX Kepler-442b.

use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::day_night::DayNightCycle;
use crate::player::Player;
use crate::state::GameState;
use crate::underwater::UnderwaterState;
use crate::world::{Biome, WorldMap};

// ==================== РЕСУРСЫ ====================

#[derive(Resource)]
pub struct AudioAssets {
    pub wind_light: Handle<AudioSource>,
    pub wind_strong: Handle<AudioSource>,
    pub forest_day: Handle<AudioSource>,
    pub forest_night: Handle<AudioSource>,
    pub ocean_waves: Handle<AudioSource>,
    pub underwater_loop: Handle<AudioSource>,
    pub step_grass: Handle<AudioSource>,
    pub step_stone: Handle<AudioSource>,
    pub step_water: Handle<AudioSource>,
    pub chop_wood: Handle<AudioSource>,
    pub pickup: Handle<AudioSource>,
    pub ui_click: Handle<AudioSource>,
    pub splash: Handle<AudioSource>,
}

#[derive(Component, Clone, Copy)]
pub struct AmbientLayer {
    pub kind: AmbientKind,
    pub target_volume: f32,
    pub fade_speed: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum AmbientKind {
    WindLight,
    WindStrong,
    ForestDay,
    ForestNight,
    Ocean,
    Underwater,
}

/// Очередь SFX. Пишется системами, читается `play_sfx_system`.
// FIX (0.20): Event → Message.
#[derive(Message, Debug, Clone, Copy)]
pub struct PlaySfx(pub SfxKind);

#[derive(Clone, Copy, Debug)]
pub enum SfxKind {
    StepGrass,
    StepStone,
    StepWater,
    Chop,
    Pickup,
    UiClick,
    Splash,
}

#[derive(Resource, Default)]
pub struct StepTimer(pub f32);

// ==================== SETUP ====================

/// Генерирует монофонический WAV в памяти.
///
/// kind:
/// 0–5 — зацикленные фоновые звуки;
/// 6–12 — короткие звуковые эффекты.
fn generate_sound_wav(kind: u8) -> Vec<u8> {
    const SAMPLE_RATE: u32 = 22_050;

    let duration = match kind {
        0..=5 => 4.0,
        6 => 0.24,  // шаг по траве
        7 => 0.18,  // шаг по камню
        8 => 0.30,  // шаг по воде
        9 => 0.28,  // удар по дереву
        10 => 0.32, // подбор предмета
        11 => 0.10, // щелчок интерфейса
        12 => 0.55, // всплеск
        _ => 0.20,
    };

    let sample_count = (SAMPLE_RATE as f32 * duration) as usize;
    let data_size = (sample_count * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_size as usize);

    // Заголовок PCM WAV: 16 бит, один канал.
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    wav.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_size.to_le_bytes());

    let mut seed = 0x1234_5678u32.wrapping_add(kind as u32 * 7919);
    let mut filtered_noise = 0.0f32;

    // У фоновых звуков частоты кратны длине цикла.
    // Это позволяет зациклить их без скачка на границе.
    let loop_wave = |t: f32, frequency: f32| (std::f32::consts::TAU * frequency * t).sin();

    for i in 0..sample_count {
        let t = i as f32 / SAMPLE_RATE as f32;
        let progress = t / duration;

        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((seed >> 8) as f32 / 8_388_607.5) - 1.0;
        filtered_noise += (noise - filtered_noise) * 0.08;

        let sample = match kind {
            // Тихий ветер.
            0 => {
                let gust = 0.55 + 0.25 * loop_wave(t, 0.25);
                gust * (loop_wave(t, 31.0) * 0.12
                    + loop_wave(t, 47.25) * 0.08
                    + loop_wave(t, 73.5) * 0.05)
            }

            // Сильный ветер.
            1 => {
                let gust = 0.65 + 0.30 * loop_wave(t, 0.5);
                gust * (loop_wave(t, 38.0) * 0.17
                    + loop_wave(t, 61.25) * 0.12
                    + loop_wave(t, 91.5) * 0.08)
            }

            // Дневной лес: тихий фон и синтетические птичьи сигналы.
            2 => {
                let bird_gate = loop_wave(t, 0.75).max(0.0).powi(12);
                loop_wave(t, 43.0) * 0.025
                    + bird_gate * loop_wave(t, 980.0) * 0.08
                    + bird_gate * loop_wave(t, 1_470.0) * 0.035
            }

            // Ночной лес: синтетические насекомые.
            3 => {
                let pulse = (0.5 + 0.5 * loop_wave(t, 3.0)).powi(4);
                pulse * (loop_wave(t, 2_100.0) * 0.045 + loop_wave(t, 2_430.0) * 0.025)
            }

            // Волны.
            4 => {
                let swell = 0.45 + 0.35 * loop_wave(t, 0.25);
                swell
                    * (loop_wave(t, 29.0) * 0.13
                        + loop_wave(t, 53.25) * 0.09
                        + loop_wave(t, 83.5) * 0.06)
            }

            // Подводный гул.
            5 => {
                let pulse = 0.65 + 0.25 * loop_wave(t, 0.25);
                pulse
                    * (loop_wave(t, 55.0) * 0.15
                        + loop_wave(t, 82.5) * 0.07
                        + loop_wave(t, 110.0) * 0.04)
            }

            // Шаг по траве.
            6 => {
                let envelope = (1.0 - progress).max(0.0).powi(3);
                envelope * (filtered_noise * 0.55 + noise * 0.08)
            }

            // Шаг по камню.
            7 => {
                let envelope = (1.0 - progress).max(0.0).powi(4);
                envelope * (loop_wave(t, 180.0) * 0.35 + noise * 0.12)
            }

            // Шаг по воде.
            8 => {
                let envelope = (1.0 - progress).max(0.0).powi(2);
                envelope * (filtered_noise * 0.65 + noise * 0.15)
            }

            // Удар по дереву.
            9 => {
                let envelope = (1.0 - progress).max(0.0).powi(4);
                envelope * (loop_wave(t, 105.0) * 0.42 + filtered_noise * 0.35)
            }

            // Подбор предмета.
            10 => {
                let envelope = (1.0 - progress).max(0.0);
                let phase = std::f32::consts::TAU * (480.0 * t + 500.0 * t * t);
                envelope * phase.sin() * 0.25
            }

            // Щелчок.
            11 => {
                let envelope = (1.0 - progress).max(0.0).powi(4);
                envelope * (loop_wave(t, 900.0) * 0.25 + noise * 0.08)
            }

            // Всплеск.
            12 => {
                let envelope = (1.0 - progress).max(0.0).powi(2);
                envelope * (filtered_noise * 0.65 + noise * 0.22)
            }

            _ => 0.0,
        };

        // Короткое затухание на краях одноразовых эффектов
        // уменьшает вероятность щелчка при запуске и завершении.
        let edge_fade = if kind >= 6 {
            let attack = (t / 0.005).clamp(0.0, 1.0);
            let release = ((duration - t) / 0.01).clamp(0.0, 1.0);
            attack * release
        } else {
            1.0
        };

        let pcm = (sample * edge_fade).clamp(-1.0, 1.0);
        let pcm = (pcm * i16::MAX as f32) as i16;
        wav.extend_from_slice(&pcm.to_le_bytes());
    }

    wav
}

fn make_audio_source(audio_sources: &mut Assets<AudioSource>, kind: u8) -> Handle<AudioSource> {
    audio_sources.add(AudioSource {
        bytes: generate_sound_wav(kind).into(),
    })
}

fn load_audio_assets(mut commands: Commands, mut audio_sources: ResMut<Assets<AudioSource>>) {
    commands.insert_resource(AudioAssets {
        wind_light: make_audio_source(&mut audio_sources, 0),
        wind_strong: make_audio_source(&mut audio_sources, 1),
        forest_day: make_audio_source(&mut audio_sources, 2),
        forest_night: make_audio_source(&mut audio_sources, 3),
        ocean_waves: make_audio_source(&mut audio_sources, 4),
        underwater_loop: make_audio_source(&mut audio_sources, 5),
        step_grass: make_audio_source(&mut audio_sources, 6),
        step_stone: make_audio_source(&mut audio_sources, 7),
        step_water: make_audio_source(&mut audio_sources, 8),
        chop_wood: make_audio_source(&mut audio_sources, 9),
        pickup: make_audio_source(&mut audio_sources, 10),
        ui_click: make_audio_source(&mut audio_sources, 11),
        splash: make_audio_source(&mut audio_sources, 12),
    });
}

fn spawn_ambient_layers(mut commands: Commands, assets: Res<AudioAssets>) {
    let layers: [(AmbientKind, Handle<AudioSource>, f32); 6] = [
        (AmbientKind::WindLight, assets.wind_light.clone(), 0.25),
        (AmbientKind::WindStrong, assets.wind_strong.clone(), 0.0),
        (AmbientKind::ForestDay, assets.forest_day.clone(), 0.0),
        (AmbientKind::ForestNight, assets.forest_night.clone(), 0.0),
        (AmbientKind::Ocean, assets.ocean_waves.clone(), 0.0),
        (AmbientKind::Underwater, assets.underwater_loop.clone(), 0.0),
    ];

    for (kind, handle, vol) in layers {
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(vol)),
            AmbientLayer {
                kind,
                target_volume: vol,
                fade_speed: 0.6,
            },
        ));
    }
}

// ==================== ЭМБИЕНТ ====================

fn compute_ambient_targets(
    map: Res<WorldMap>,
    cycle: Res<DayNightCycle>,
    underwater: Res<UnderwaterState>,
    player_q: Query<&Transform, With<Player>>,
    mut q: Query<&mut AmbientLayer>,
) {
    let Ok(pt) = player_q.single() else { return };
    let p = pt.translation;
    let s = map.sample(p.x, p.z);

    let day = (0.5 - 0.5 * (cycle.time * std::f32::consts::TAU).cos()).clamp(0.0, 1.0);

    let (wind_light, wind_strong, forest_day, forest_night, ocean, uw) = if underwater.active {
        (0.05, 0.0, 0.0, 0.0, 0.0, 0.9)
    } else {
        let alt = (p.y - s.elevation).max(0.0);
        let wind_alt = (alt / 600.0).clamp(0.0, 1.0);
        let mountain =
            matches!(s.biome, Biome::Mountain | Biome::SnowPeaks | Biome::Tundra) as i32 as f32;

        let wind_light_v = 0.20 + wind_alt * 0.25 + mountain * 0.15;
        let wind_strong_v = (wind_alt * 0.55 + mountain * 0.45).min(1.0);

        let forest_bias = match s.biome {
            Biome::Forest => 0.55,
            Biome::Rainforest => 0.70,
            Biome::Taiga => 0.45,
            Biome::Swamp => 0.50,
            Biome::Grassland | Biome::Field | Biome::Savanna => 0.15,
            Biome::Tundra => 0.05,
            Biome::Mountain | Biome::SnowPeaks => 0.02,
            _ => 0.08,
        };
        let forest_day_v = forest_bias * day;
        let forest_night_v = forest_bias * (1.0 - day) * 0.85;

        let ocean_v = match s.biome {
            Biome::Ocean => 0.65,
            Biome::Beach => 0.55,
            Biome::Lake => 0.25,
            Biome::River => 0.15,
            _ => 0.0,
        };

        (
            wind_light_v,
            wind_strong_v,
            forest_day_v,
            forest_night_v,
            ocean_v,
            0.0,
        )
    };

    for mut layer in &mut q {
        layer.target_volume = match layer.kind {
            AmbientKind::WindLight => wind_light,
            AmbientKind::WindStrong => wind_strong,
            AmbientKind::ForestDay => forest_day,
            AmbientKind::ForestNight => forest_night,
            AmbientKind::Ocean => ocean,
            AmbientKind::Underwater => uw,
        };
    }
}

fn fade_ambient_volumes(time: Res<Time>, mut q: Query<(&AmbientLayer, &mut AudioSink)>) {
    let dt = time.delta_secs();
    for (layer, mut sink) in &mut q {
        // FIX (0.20): Volume::to_linear() возвращает f32, а не Option<f32>.
        let current = sink.volume().to_linear();
        let diff = layer.target_volume - current;
        if diff.abs() < 0.004 {
            continue;
        }
        let step = diff.signum() * (layer.fade_speed * dt).min(diff.abs());
        sink.set_volume(Volume::Linear((current + step).clamp(0.0, 1.0)));
    }
}

// ==================== SFX ====================

fn play_sfx_system(
    // FIX (0.20): EventReader → MessageReader.
    mut events: MessageReader<PlaySfx>,
    assets: Res<AudioAssets>,
    mut commands: Commands,
) {
    for ev in events.read() {
        let (handle, vol) = match ev.0 {
            SfxKind::StepGrass => (assets.step_grass.clone(), 0.35),
            SfxKind::StepStone => (assets.step_stone.clone(), 0.40),
            SfxKind::StepWater => (assets.step_water.clone(), 0.45),
            SfxKind::Chop => (assets.chop_wood.clone(), 0.65),
            SfxKind::Pickup => (assets.pickup.clone(), 0.50),
            SfxKind::UiClick => (assets.ui_click.clone(), 0.35),
            SfxKind::Splash => (assets.splash.clone(), 0.60),
        };
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(vol)),
        ));
    }
}

fn auto_footsteps(
    time: Res<Time>,
    mut timer: ResMut<StepTimer>,
    player_q: Query<(&Transform, &Player)>,
    map: Res<WorldMap>,
    // FIX (0.20): EventWriter → MessageWriter.
    mut sfx: MessageWriter<PlaySfx>,
) {
    let Ok((pt, player)) = player_q.single() else {
        return;
    };

    if player.current_speed < 0.5 {
        timer.0 = 0.0;
        return;
    }

    timer.0 -= time.delta_secs();
    if timer.0 > 0.0 {
        return;
    }

    let interval = (0.55 - player.current_speed * 0.03).clamp(0.22, 0.55);
    timer.0 = interval;

    let s = map.sample(pt.translation.x, pt.translation.z);
    let kind = if s.has_water() {
        SfxKind::StepWater
    } else if s.elevation > 300.0
        || matches!(s.biome, Biome::Mountain | Biome::SnowPeaks | Biome::Canyon)
    {
        SfxKind::StepStone
    } else {
        SfxKind::StepGrass
    };
    sfx.write(PlaySfx(kind));
}

// ==================== ПЛАГИН ====================

pub struct AudioPlugin;

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        // FIX (0.20): add_event → add_message.
        app.add_message::<PlaySfx>()
            .init_resource::<StepTimer>()
            .add_systems(Startup, (load_audio_assets, spawn_ambient_layers).chain())
            .add_systems(
                Update,
                (
                    compute_ambient_targets,
                    fade_ambient_volumes,
                    play_sfx_system,
                    auto_footsteps,
                )
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
