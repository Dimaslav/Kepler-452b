//! Централизованное логирование игры.
//!
//! Отслеживает:
//!   * старт / остановку приложения и переходы состояний (MainMenu / Playing / Paused);
//!   * жизненный цикл игрока: спавн, смена режима скорости, вход/выход из воды,
//!     первое лицо vs третье;
//!   * биом под игроком (раз в N секунд);
//!   * фазу суток (рассвет / полдень / закат / полночь) — только на переходах;
//!   * подводный статус камеры (вход / выход из воды);
//!   * периодическую сводку (FPS, координаты, биом, фауна, чанки).
//!
//! Настройка через env:
//!   IP_LOG_INTERVAL=2.0  — интервал сводки, с
//!   IP_LOG_FRAME=1       — покадровый trace (очень шумно!)
//!   RUST_LOG=ip=info     — фильтрация по target'ам

use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::prelude::*;

use crate::creature::{Fauna, FaunaSpecies};
use crate::day_night::DayNightCycle;
use crate::discovery::DiscoveryMap;
use crate::player::{Player, SpeedMode};
use crate::state::GameState;
use crate::underwater::UnderwaterState;
use crate::vegetation::LoadedChunks;
use crate::world::WorldMap;

/// Интервал периодической сводки в секундах.
const DEFAULT_STATUS_INTERVAL: f32 = 5.0;

#[derive(Resource)]
pub struct LogConfig {
    pub status_interval: f32,
    pub trace_every_frame: bool,
}

impl Default for LogConfig {
    fn default() -> Self {
        let status_interval = std::env::var("IP_LOG_INTERVAL")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(DEFAULT_STATUS_INTERVAL);
        let trace_every_frame = std::env::var("IP_LOG_FRAME")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);
        Self {
            status_interval,
            trace_every_frame,
        }
    }
}

/// Кэш предыдущего состояния — логируем только ИЗМЕНЕНИЯ.
#[derive(Resource, Default)]
pub struct PrevSnapshot {
    player_mode: Option<SpeedMode>,
    player_first_person: Option<bool>,
    player_swimming: Option<bool>,
    underwater_active: Option<bool>,
    day_phase: Option<DayPhase>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DayPhase {
    Night,
    Dawn,
    Noon,
    Dusk,
}

fn day_phase_of(t: f32) -> DayPhase {
    match t {
        x if x < 0.20 => DayPhase::Night,
        x if x < 0.30 => DayPhase::Dawn,
        x if x < 0.70 => DayPhase::Noon,
        x if x < 0.80 => DayPhase::Dusk,
        _ => DayPhase::Night,
    }
}

// ==================== LIFECYCLE ====================

fn log_startup_info(cfg: Res<LogConfig>) {
    info!(target: "ip::boot", "═══ ЗАПУСК БЕСКОНЕЧНОЙ ПЛАНЕТЫ ═══");
    info!(target: "ip::boot", "  Версия      : {}", env!("CARGO_PKG_VERSION"));
    info!(target: "ip::boot", "  Профиль     : {}", if cfg!(debug_assertions) { "debug" } else { "release" });
    info!(target: "ip::boot", "  Статус-логи : каждые {:.1} с", cfg.status_interval);
    info!(target: "ip::boot", "  Frame-trace : {}", cfg.trace_every_frame);
    info!(target: "ip::boot", "  Фильтр логов: задаётся через RUST_LOG");
}

fn log_menu_enter() {
    info!(target: "ip::state", "▸ ГЛАВНОЕ МЕНЮ");
}

fn log_playing_enter() {
    info!(target: "ip::state", "▸ ИГРА (Playing)");
}

fn log_paused_enter() {
    info!(target: "ip::state", "▸ ПАУЗА");
}

fn log_playing_exit() {
    info!(target: "ip::state", "◂ ВЫХОД из Playing");
}

// ==================== ИГРОК ====================

#[allow(clippy::type_complexity)]
fn log_player_changes(
    mut prev: ResMut<PrevSnapshot>,
    q: Query<(&Player, &Transform), Changed<Player>>,
) {
    let Ok((player, tf)) = q.single() else { return };
    let p = tf.translation;

    if prev.player_mode != Some(player.speed_mode) {
        info!(
            target: "ip::player",
            "Режим скорости: {} → {:?} (скорость {:.1} м/с)",
            prev.player_mode.map(|m| format!("{m:?}")).unwrap_or("—".into()),
            player.speed_mode,
            player.current_speed,
        );
        prev.player_mode = Some(player.speed_mode);
    }

    if prev.player_first_person != Some(player.first_person) {
        info!(
            target: "ip::player",
            "Камера: {} (позиция {:.0}/{:.0}/{:.0})",
            if player.first_person { "1-е лицо" } else { "3-е лицо" },
            p.x, p.y, p.z,
        );
        prev.player_first_person = Some(player.first_person);
    }

    if prev.player_swimming != Some(player.swimming) {
        if player.swimming {
            info!(target: "ip::player", "▸ ВОШЁЛ В ВОДУ (плавание)");
        } else {
            info!(target: "ip::player", "◂ ВЫШЕЛ ИЗ ВОДЫ");
        }
        prev.player_swimming = Some(player.swimming);
    }
}

// ==================== ПОДВОДНЫЙ РЕЖИМ (камера) ====================

fn log_underwater_transitions(mut prev: ResMut<PrevSnapshot>, uw: Res<UnderwaterState>) {
    if prev.underwater_active == Some(uw.active) {
        return;
    }
    if uw.active {
        info!(
            target: "ip::underwater",
            "▸ КАМЕРА ПОД ВОДОЙ (глубина {:.2} м, {})",
            uw.depth,
            if uw.lake { "озеро" } else { "река/океан" },
        );
    } else {
        info!(target: "ip::underwater", "◂ КАМЕРА НАД ВОДОЙ");
    }
    prev.underwater_active = Some(uw.active);
}

// ==================== ВРЕМЯ СУТОК ====================

fn log_day_night_phase(mut prev: ResMut<PrevSnapshot>, cycle: Res<DayNightCycle>) {
    let phase = day_phase_of(cycle.time);
    if prev.day_phase == Some(phase) {
        return;
    }
    let hours = cycle.time * 24.0;
    let h = hours.floor() as u32;
    let m = ((hours - hours.fract()) * 60.0) as u32;
    info!(
        target: "ip::daynight",
        "Фаза суток: {:?} ({:02}:{:02})",
        phase, h, m,
    );
    prev.day_phase = Some(phase);
}

// ==================== ПЕРИОДИЧЕСКАЯ СВОДКА ====================

#[allow(clippy::too_many_arguments)]
fn log_periodic_status(
    time: Res<Time>,
    cfg: Res<LogConfig>,
    diag: Res<DiagnosticsStore>,
    player_q: Query<(&Player, &Transform)>,
    fauna_q: Query<&Fauna>,
    loaded: Res<LoadedChunks>,
    discovery: Res<DiscoveryMap>,
    map: Res<WorldMap>,
    mut timer: Local<f32>,
) {
    *timer -= time.delta_secs();
    if *timer > 0.0 {
        return;
    }
    *timer = cfg.status_interval;

    let fps = diag
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|d| d.smoothed())
        .unwrap_or(0.0);

    let Ok((player, tf)) = player_q.single() else {
        debug!(target: "ip::status", "FPS≈{:.0} | игрок ещё не заспавнен", fps);
        return;
    };
    let p = tf.translation;
    let s = map.sample(p.x, p.z);

    // Разбивка фауны по видам.
    let mut arma = 0usize;
    let mut sable = 0usize;
    let mut thal = 0usize;
    for f in fauna_q.iter() {
        match f.species {
            FaunaSpecies::Armatotherium => arma += 1,
            FaunaSpecies::Sablewing => sable += 1,
            FaunaSpecies::Thalassopod => thal += 1,
        }
    }

    info!(
        target: "ip::status",
        "─── СВОДКА ─── \
         FPS≈{:.0} | pos=({:.0},{:.0},{:.0}) | alt={:.0}м | {} | {:.0}°C | вл.{:.0}% | \
         режим={:?} | {:.1} м/с | {} | \
         фауна: {} (arma={}, sable={}, thal={}) | \
         чанки: {} | изучено клеток: {}",
        fps,
        p.x, p.y, p.z,
        p.y - s.elevation,
        s.biome.name(),
        s.temperature,
        s.moisture * 100.0,
        player.speed_mode,
        player.current_speed,
        if player.swimming { "ПЛАВАНИЕ" }
        else if player.first_person { "1-е лицо" }
        else { "3-е лицо" },
        arma + sable + thal,
        arma, sable, thal,
        loaded.chunks.len(),
        discovery.cells_opened,
    );
}

// ==================== ПОКАДРОВЫЙ TRACE ====================

#[allow(clippy::type_complexity)]
fn log_per_frame_trace(
    cfg: Res<LogConfig>,
    time: Res<Time>,
    player_q: Query<&Transform, With<Player>>,
    mut frame: Local<u64>,
) {
    if !cfg.trace_every_frame {
        return;
    }
    // FIX (0.20): Time::elapsed_frames() удалён. Используем собственный
    // Local<u64> счётчик кадров.
    *frame += 1;
    let Ok(tf) = player_q.single() else { return };
    let p = tf.translation;
    trace!(
        target: "ip::frame",
        "frame={} t={:.3}s pos=({:.2},{:.2},{:.2})",
        *frame,
        time.elapsed_secs_f64(),
        p.x, p.y, p.z,
    );
}

// ==================== ПЛАГИН ====================

pub struct LoggingPlugin;

impl Plugin for LoggingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LogConfig>()
            .init_resource::<PrevSnapshot>()
            .add_systems(Startup, log_startup_info)
            .add_systems(OnEnter(GameState::MainMenu), log_menu_enter)
            .add_systems(OnEnter(GameState::Playing), log_playing_enter)
            .add_systems(OnEnter(GameState::Paused), log_paused_enter)
            .add_systems(OnExit(GameState::Playing), log_playing_exit)
            .add_systems(
                Update,
                (
                    log_player_changes,
                    log_underwater_transitions,
                    log_day_night_phase,
                    log_periodic_status,
                    log_per_frame_trace,
                )
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
