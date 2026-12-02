//! Sway, LOD-cull, очистка при выходе в меню.
//!
//! FIX (Stage 3 wind): иерархический ветер.
//!   layer 0 — ствол (медленно, малая амплитуда);
//!   layer 1 — ветви/крона (средняя частота);
//!   layer 2 — листья/трава (быстро, малая амплитуда).
//! Плюс spatial phase — по лесу идут волны, соседние деревья
//! движутся похоже, но не синхронно.

use bevy::prelude::*;

use crate::player::Player;

use super::{InChunk, LoadedChunks, LodCull, Wind, WindSway};

pub(super) const WIND_RANGE: f32 = 140.0;

pub(super) fn update_wind(time: Res<Time>, mut wind: ResMut<Wind>) {
    wind.time += time.delta_secs();
    wind.strength = 0.7 + 0.4 * (wind.time * 0.25).sin();
}

pub(super) fn wind_sway(
    wind: Res<Wind>,
    player_q: Query<&GlobalTransform, (With<Player>, Without<WindSway>)>,
    mut q: Query<(&WindSway, &GlobalTransform, &mut Transform), (Without<Player>, With<InChunk>)>,
) {
    let Ok(pt) = player_q.single() else { return };
    let range_sq = WIND_RANGE * WIND_RANGE;

    let t = wind.time;

    for (sway, gtr, mut tr) in q.iter_mut() {
        let pos = gtr.translation();
        if pos.distance_squared(pt.translation()) > range_sq {
            continue;
        }

        // Spatial phase: волны по лесу.
        let spatial = (pos.x * 0.018 + pos.z * 0.013).sin() * 0.5 + 0.5;

        // Три частотных полосы.
        let (freq, amp_mul) = match sway.layer {
            0 => (0.45, 0.35),
            1 => (1.30, 1.00),
            _ => (2.60, 0.65),
        };

        let phase = t * freq + sway.phase + spatial * 1.2;
        let amp = sway.strength * wind.strength * amp_mul;

        let rx = phase.sin() * amp;
        let rz = (phase * 0.8 + 1.7).sin() * amp * 0.7;

        tr.rotation = Quat::from_rotation_y(sway.base_yaw)
            * Quat::from_rotation_x(rx)
            * Quat::from_rotation_z(rz);
    }
}

pub(super) fn lod_cull(
    player_q: Query<&GlobalTransform, (With<Player>, Without<LodCull>)>,
    mut q: Query<(&GlobalTransform, &LodCull, &mut Visibility), Without<Player>>,
) {
    let Ok(pt) = player_q.single() else { return };
    for (t, lod, mut vis) in q.iter_mut() {
        let hidden = t.translation().distance_squared(pt.translation()) > lod.radius * lod.radius;
        *vis = if hidden {
            Visibility::Hidden
        } else {
            Visibility::Visible
        };
    }
}

pub(super) fn clear_vegetation_on_menu(
    mut commands: Commands,
    mut loaded: ResMut<LoadedChunks>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (_, data) in loaded.chunks.drain() {
        for e in data.roots {
            let _ = commands.entity(e).try_despawn();
        }
        if let Some(h) = data.moss_mesh {
            meshes.remove(&h);
        }
    }
}
