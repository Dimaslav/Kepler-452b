use bevy::prelude::*;

use crate::state::GameState;

#[derive(Resource)]
pub struct DayNightCycle {
    /// 0.0 = 00:00, 0.25 = 06:00, 0.5 = 12:00, 0.75 = 18:00
    pub time: f32,
    /// Доля суток в секунду. 0.003 ≈ 333 сек ≈ 5.5 минуты на сутки.
    pub speed: f32,
}

impl Default for DayNightCycle {
    fn default() -> Self {
        Self {
            time: 0.5, // старт в полдень
            speed: 0.003,
        }
    }
}

#[derive(Resource)]
pub struct SunDirection(pub Vec3);

impl Default for SunDirection {
    fn default() -> Self {
        Self(Vec3::Y)
    }
}

#[derive(Component)]
pub struct Sun;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DayNightSet;

const AXIAL_TILT: f32 = 0.20;

pub fn update_day_night(
    time: Res<Time>,
    mut cycle: ResMut<DayNightCycle>,
    mut sun_dir: ResMut<SunDirection>,
) {
    cycle.time = (cycle.time + cycle.speed * time.delta_secs()).rem_euclid(1.0);

    let angle = cycle.time * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;

    let flat = Vec3::new(angle.cos(), angle.sin(), 0.0);
    let dir = Quat::from_rotation_x(AXIAL_TILT) * flat;
    sun_dir.0 = dir.normalize();
}

/// LOG: единоразовый отчёт о настройках цикла суток при старте.
fn log_setup(cycle: Res<DayNightCycle>) {
    let day_secs = 1.0 / cycle.speed;
    info!(
        target: "ip::daynight",
        "Цикл суток: speed={:.4} ({:.0} с = {:.1} мин на сутки), наклон оси={:.0}°",
        cycle.speed,
        day_secs,
        day_secs / 60.0,
        AXIAL_TILT.to_degrees(),
    );
    let h = cycle.time * 24.0;
    info!(
        target: "ip::daynight",
        "Старт: {:02}:{:02} (полдень)",
        h.floor() as u32,
        ((h - h.floor()) * 60.0) as u32,
    );
}

pub struct DayNightPlugin;

impl Plugin for DayNightPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DayNightCycle>()
            .init_resource::<SunDirection>()
            .add_systems(Startup, log_setup)
            .add_systems(
                Update,
                update_day_night
                    .in_set(DayNightSet)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
