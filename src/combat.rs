//! Бой с враждебной фауной Kepler-442b.
//!
//! Apex-хищник. Палитра — `graphics::palette::apex`.

use bevy::prelude::*;

use crate::camera::{CameraOrderSet, MainCamera};
use crate::graphics::palette::apex as apal;
use crate::inventory::{InventoryUiOpen, ItemKind, WorldItem};
use crate::player::{Player, SolidCollider};
use crate::settings::SettingsUiOpen;
use crate::state::GameState;
use crate::woodcutting::{Choppable, LogAssets};
use crate::world::{Biome, WorldMap};

use crate::building::{BuildPreview, BuildingUiOpen};
use crate::crafting::CraftingUiOpen;
use crate::journal::JournalUiOpen;

// ==================== КОНСТАНТЫ ====================

const TARGET_FADE_SECS: f32 = 3.0;

const ATTACK_RANGE: f32 = 4.0;
const ATTACK_DAMAGE: f32 = 25.0;
const ATTACK_COOLDOWN: f32 = 0.45;

// Apex — хищник
const APEX_SPAWN_CELL: f32 = 600.0;
const APEX_SPAWN_DIST: f32 = 400.0;
const APEX_DESPAWN_DIST: f32 = 800.0;
const APEX_MAX_ALIVE: usize = 4;
const APEX_AGGRO_RANGE: f32 = 35.0;
const APEX_ATTACK_RANGE: f32 = 2.8;
const APEX_DAMAGE: f32 = 8.0;
const APEX_ATTACK_COOLDOWN: f32 = 1.4;
const APEX_SPEED_CHASE: f32 = 6.5;
const APEX_SPEED_PATROL: f32 = 1.2;
const APEX_HP: f32 = 120.0;
const APEX_RETREAT_HP_FRAC: f32 = 0.25;
const APEX_RETREAT_TIME: f32 = 8.0;
const APEX_RADIUS: f32 = 0.9;
const APEX_LEG_H: f32 = 0.7;

const LOOT_PICKUP_RADIUS: f32 = 2.4;
const LOOT_SPAWN_DELAY: f32 = 0.6;

const PLAYER_REGEN_PER_SEC: f32 = 0.1;

// ==================== COMBAT TARGET ====================

#[derive(Resource, Default)]
pub struct CombatTarget {
    pub active: bool,
    pub hp: f32,
    pub max_hp: f32,
    pub fade_timer: f32,
    pub label: String,
}

impl CombatTarget {
    pub fn set(&mut self, hp: f32, max_hp: f32, label: &str) {
        self.active = true;
        self.hp = hp;
        self.max_hp = max_hp;
        self.fade_timer = TARGET_FADE_SECS;
        self.label = label.to_string();
    }
}

// ==================== КОМПОНЕНТЫ ВРАГА ====================

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AggroState {
    Idle,
    Chasing,
    Attacking,
    Retreating,
}

#[derive(Component)]
pub struct Hostile {
    pub hp: f32,
    pub max_hp: f32,
    pub damage: f32,
    pub attack_range: f32,
    pub attack_cooldown: f32,
    pub speed_chase: f32,
    pub speed_patrol: f32,
    pub aggro_range: f32,
    pub loot: ItemKind,
    pub loot_count: u32,

    pub heading: f32,
    pub state: AggroState,
    pub attack_timer: f32,
    pub retreat_timer: f32,
    pub wander_timer: f32,
    pub target: Option<Entity>,
    pub anim_phase: f32,
}

#[derive(Component)]
pub struct HostileLeg {
    pub front: bool,
    pub left: bool,
}

#[derive(Component)]
pub struct HostileBody;

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Default)]
pub struct HostileRegistry {
    pub alive: Vec<Entity>,
}

#[derive(Resource)]
struct HostileAssets {
    body: Handle<Mesh>,
    head: Handle<Mesh>,
    leg: Handle<Mesh>,
    eye: Handle<Mesh>,
    skin_mat: Handle<StandardMaterial>,
    fur_mat: Handle<StandardMaterial>,
    eye_mat: Handle<StandardMaterial>,
}

// ==================== SETUP ====================

fn setup_hostile_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body = meshes.add(Sphere::new(1.0).mesh().ico(3).unwrap());
    let head = meshes.add(Sphere::new(0.42).mesh().ico(3).unwrap());
    let leg = meshes.add(Capsule3d::new(0.13, 0.7));
    let eye = meshes.add(Sphere::new(0.07).mesh().ico(2).unwrap());

    let skin_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(apal::SKIN.x, apal::SKIN.y, apal::SKIN.z),
        perceptual_roughness: 0.85,
        ..default()
    });
    let fur_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(apal::FUR.x, apal::FUR.y, apal::FUR.z),
        perceptual_roughness: 0.95,
        ..default()
    });
    let eye_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(apal::EYE.x, apal::EYE.y, apal::EYE.z),
        emissive: LinearRgba::new(
            apal::EYE_EMISSIVE.0,
            apal::EYE_EMISSIVE.1,
            apal::EYE_EMISSIVE.2,
            apal::EYE_EMISSIVE.3,
        ),
        ..default()
    });

    commands.insert_resource(HostileAssets {
        body,
        head,
        leg,
        eye,
        skin_mat,
        fur_mat,
        eye_mat,
    });
}

// ==================== SPAWN ====================

fn spawn_apex(commands: &mut Commands, assets: &HostileAssets, pos: Vec3, heading: f32) -> Entity {
    let root = commands
        .spawn((
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(heading)),
            Hostile {
                hp: APEX_HP,
                max_hp: APEX_HP,
                damage: APEX_DAMAGE,
                attack_range: APEX_ATTACK_RANGE,
                attack_cooldown: APEX_ATTACK_COOLDOWN,
                speed_chase: APEX_SPEED_CHASE,
                speed_patrol: APEX_SPEED_PATROL,
                aggro_range: APEX_AGGRO_RANGE,
                loot: ItemKind::Branch,
                loot_count: 3,
                heading,
                state: AggroState::Idle,
                attack_timer: 0.0,
                retreat_timer: 0.0,
                wander_timer: 2.0,
                target: None,
                anim_phase: 0.0,
            },
            SolidCollider {
                radius: APEX_RADIUS,
            },
            Name::new("Apex"),
        ))
        .id();

    let body_root = commands.spawn((Transform::default(), HostileBody)).id();
    commands.entity(root).add_child(body_root);

    commands.entity(body_root).with_children(|c| {
        c.spawn((
            Mesh3d(assets.body.clone()),
            MeshMaterial3d(assets.skin_mat.clone()),
            Transform::from_xyz(0.0, 0.9, 0.0).with_scale(Vec3::new(0.55, 0.5, 1.1)),
        ));
        c.spawn((
            Mesh3d(assets.body.clone()),
            MeshMaterial3d(assets.fur_mat.clone()),
            Transform::from_xyz(0.0, 1.15, 0.0).with_scale(Vec3::new(0.5, 0.25, 1.0)),
        ));
        c.spawn((
            Mesh3d(assets.head.clone()),
            MeshMaterial3d(assets.skin_mat.clone()),
            Transform::from_xyz(0.0, 1.15, -1.15),
        ));
        c.spawn((
            Mesh3d(assets.eye.clone()),
            MeshMaterial3d(assets.eye_mat.clone()),
            Transform::from_xyz(0.14, 1.2, -1.45),
        ));
        c.spawn((
            Mesh3d(assets.eye.clone()),
            MeshMaterial3d(assets.eye_mat.clone()),
            Transform::from_xyz(-0.14, 1.2, -1.45),
        ));
    });

    for (front, left, x, z) in [
        (true, true, -0.32, -0.7),
        (true, false, 0.32, -0.7),
        (false, true, -0.32, 0.7),
        (false, false, 0.32, 0.7),
    ] {
        commands.entity(root).with_children(|c| {
            c.spawn((
                Transform::from_xyz(x, APEX_LEG_H, z),
                HostileLeg { front, left },
            ))
            .with_children(|p| {
                p.spawn((
                    Mesh3d(assets.leg.clone()),
                    MeshMaterial3d(assets.fur_mat.clone()),
                    Transform::from_xyz(0.0, -0.35, 0.0),
                ));
            });
        });
    }

    root
}

// ==================== МЕНЕДЖЕР ПОПУЛЯЦИИ ====================

#[allow(clippy::too_many_arguments)]
fn hostile_manager(
    mut commands: Commands,
    time: Res<Time>,
    player_q: Query<&Transform, (With<Player>, Without<Hostile>)>,
    hostiles_q: Query<(Entity, &Transform), With<Hostile>>,
    assets: Res<HostileAssets>,
    map: Res<WorldMap>,
    mut registry: ResMut<HostileRegistry>,
    mut check_timer: Local<f32>,
) {
    let Ok(pt) = player_q.single() else { return };
    let player_pos = pt.translation;

    let mut to_remove: Vec<Entity> = Vec::new();
    for (e, tr) in &hostiles_q {
        if tr.translation.distance(player_pos) > APEX_DESPAWN_DIST {
            to_remove.push(e);
        }
    }
    for e in to_remove {
        let _ = commands.entity(e).try_despawn();
    }
    registry.alive.retain(|e| hostiles_q.get(*e).is_ok());

    *check_timer -= time.delta_secs();
    if *check_timer > 0.0 {
        return;
    }
    *check_timer = 2.0;

    let alive_now = hostiles_q.iter().count();
    if alive_now >= APEX_MAX_ALIVE {
        return;
    }

    let cell = IVec2::new(
        (player_pos.x / APEX_SPAWN_CELL).floor() as i32,
        (player_pos.z / APEX_SPAWN_CELL).floor() as i32,
    );

    for dz in -1..=1 {
        for dx in -1..=1 {
            if registry.alive.len() >= APEX_MAX_ALIVE {
                return;
            }
            let c = cell + IVec2::new(dx, dz);
            let center = Vec3::new(
                (c.x as f32 + 0.5) * APEX_SPAWN_CELL,
                0.0,
                (c.y as f32 + 0.5) * APEX_SPAWN_CELL,
            );
            if center.distance(player_pos) > APEX_SPAWN_DIST {
                continue;
            }
            let too_close = hostiles_q
                .iter()
                .any(|(_, tr)| tr.translation.distance(center) < APEX_SPAWN_CELL * 0.5);
            if too_close {
                continue;
            }

            let s = map.sample(center.x, center.z);
            if s.has_water() || s.elevation < 5.0 {
                continue;
            }
            if !matches!(
                s.biome,
                Biome::Forest | Biome::Rainforest | Biome::Taiga | Biome::Grassland
            ) {
                continue;
            }

            let heading = (center.x * 0.1).sin() * std::f32::consts::TAU;
            let pos = Vec3::new(center.x, s.elevation, center.z);
            let e = spawn_apex(&mut commands, &assets, pos, heading);
            registry.alive.push(e);
            info!(target: "ip::combat", "Спавн хищника: ({:.0}, {:.0})", pos.x, pos.z);
        }
    }
}

// ==================== ИИ ХИЩНИКА ====================

#[allow(clippy::too_many_arguments)]
fn hostile_ai(
    time: Res<Time>,
    map: Res<WorldMap>,
    player_q: Query<(Entity, &Transform, &Player), Without<Hostile>>,
    mut hostiles_q: Query<(Entity, &mut Hostile, &mut Transform), Without<Player>>,
) {
    let Ok((player_e, pt, player)) = player_q.single() else {
        return;
    };
    let player_pos = pt.translation;
    let player_alive = player.health_public() > 0.0;
    let dt = time.delta_secs();

    for (e, mut h, mut tr) in &mut hostiles_q {
        let dist = tr.translation.distance(player_pos);

        match h.state {
            AggroState::Idle => {
                if player_alive && dist < h.aggro_range {
                    h.state = AggroState::Chasing;
                    h.target = Some(player_e);
                    info!(target: "ip::combat", "Хищник заметил игрока ({:.0} м)", dist);
                } else {
                    h.wander_timer -= dt;
                    if h.wander_timer <= 0.0 {
                        let bits = e.to_bits();
                        let a = ((bits >> 16) & 0xFFFF) as f32 / 65535.0;
                        let b = (bits & 0xFFFF) as f32 / 65535.0;
                        h.heading += (a - 0.5) * 2.0;
                        h.wander_timer = 3.0 + b * 4.0;
                    }
                }
            }
            AggroState::Chasing => {
                if h.hp / h.max_hp < APEX_RETREAT_HP_FRAC {
                    h.state = AggroState::Retreating;
                    h.retreat_timer = APEX_RETREAT_TIME;
                } else if dist < h.attack_range {
                    h.state = AggroState::Attacking;
                    h.attack_timer = 0.0;
                } else if dist > h.aggro_range * 1.4 {
                    h.state = AggroState::Idle;
                    h.target = None;
                }
            }
            AggroState::Attacking => {
                if dist > h.attack_range * 1.3 {
                    h.state = AggroState::Chasing;
                }
            }
            AggroState::Retreating => {
                h.retreat_timer -= dt;
                if h.retreat_timer <= 0.0 {
                    h.state = AggroState::Idle;
                    h.target = None;
                }
            }
        }

        let target_pos = match h.state {
            AggroState::Chasing | AggroState::Attacking => player_pos,
            AggroState::Retreating => {
                let away = (tr.translation - player_pos).normalize_or_zero();
                tr.translation + away * 20.0
            }
            AggroState::Idle => {
                let fwd = Vec3::new(h.heading.sin(), 0.0, -h.heading.cos());
                tr.translation + fwd * 5.0
            }
        };

        let to_target = target_pos - tr.translation;
        let to_target_h = Vec3::new(to_target.x, 0.0, to_target.z);
        if to_target_h.length_squared() > 0.01 {
            let desired = to_target_h.x.atan2(-to_target_h.z);
            let mut diff = desired - h.heading;
            while diff > std::f32::consts::PI {
                diff -= std::f32::consts::TAU;
            }
            while diff < -std::f32::consts::PI {
                diff += std::f32::consts::TAU;
            }
            h.heading += diff.clamp(-3.0 * dt, 3.0 * dt);
        }

        let dir = Vec3::new(h.heading.sin(), 0.0, -h.heading.cos());
        let speed = match h.state {
            AggroState::Idle => h.speed_patrol,
            _ => h.speed_chase,
        };
        let step = dir * speed * dt;
        let new = tr.translation + step;

        let ns = map.sample(new.x, new.z);
        if !ns.has_water() && (ns.elevation - tr.translation.y).abs() < 1.5 {
            tr.translation = Vec3::new(new.x, ns.elevation, new.z);
            tr.rotation = Quat::from_rotation_y(h.heading);
        }

        h.anim_phase += speed * dt * 4.0;
    }
}

// ==================== УРОН ИГРОКУ ====================

fn player_damage_tick(
    time: Res<Time>,
    mut player_q: Query<&mut Player>,
    mut hostiles_q: Query<&mut Hostile>,
    mut death_ev: MessageWriter<PlayerDied>,
) {
    let Ok(mut player) = player_q.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    let mut total_dmg = 0.0;
    for mut h in &mut hostiles_q {
        if h.state != AggroState::Attacking {
            continue;
        }
        h.attack_timer -= dt;
        if h.attack_timer <= 0.0 {
            h.attack_timer = h.attack_cooldown;
            total_dmg += h.damage;
        }
    }

    if total_dmg > 0.0 {
        info!(
            target: "ip::combat",
            "Игрок получил {:.1} урона (HP было {:.1})",
            total_dmg,
            player.health_public()
        );
        if player.damage(total_dmg) {
            death_ev.write(PlayerDied);
        }
    }

    if player.health_public() < 100.0 && player.health_public() > 0.0 {
        player.heal(PLAYER_REGEN_PER_SEC * dt);
    }
}

// ==================== СМЕРТЬ ИГРОКА ====================

#[derive(Message, Clone, Copy)]
pub struct PlayerDied;

fn handle_player_death(
    mut ev: MessageReader<PlayerDied>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if ev.read().next().is_none() {
        return;
    }
    warn!(target: "ip::combat", "Игрок погиб → главное меню");
    next_state.set(GameState::MainMenu);
}

// ==================== АТАКА ИГРОКА ====================

#[allow(clippy::too_many_arguments)]
fn attack_system(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    settings_open: Res<SettingsUiOpen>,
    inventory_open: Res<InventoryUiOpen>,
    crafting_open: Res<CraftingUiOpen>,
    journal_open: Res<JournalUiOpen>,
    build_preview: Res<BuildPreview>,
    building_ui: Res<BuildingUiOpen>,
    cam_q: Query<&GlobalTransform, With<MainCamera>>,
    mut hostiles_q: Query<(Entity, &GlobalTransform, &mut Hostile)>,
    mut trees_q: Query<(Entity, &GlobalTransform, &mut Choppable)>,
    mut target: ResMut<CombatTarget>,
    logs: Res<LogAssets>,
    mut commands: Commands,
    mut cooldown: Local<f32>,
) {
    let dt = time.delta_secs();
    *cooldown = (*cooldown - dt).max(0.0);

    if settings_open.0
        || inventory_open.0
        || crafting_open.0
        || journal_open.0
        || building_ui.0
        || build_preview.kind.is_some()
    {
        return;
    }
    if !mouse.pressed(MouseButton::Left) || *cooldown > 0.0 {
        return;
    }

    let Ok(cam) = cam_q.single() else { return };
    let origin = cam.translation();
    let dir = cam.forward().as_vec3().normalize_or_zero();

    *cooldown = ATTACK_COOLDOWN;

    // 1) Враги
    let mut best_enemy: Option<(Entity, f32)> = None;
    for (e, tr, _) in hostiles_q.iter() {
        let base = tr.translation();
        let reach = ATTACK_RANGE + 2.0;
        let d2 = (base - origin).length_squared();
        if d2 > reach * reach {
            continue;
        }
        if let Some(t) = ray_sphere(origin, dir, base, APEX_RADIUS + 0.6) {
            if t <= ATTACK_RANGE && best_enemy.map_or(true, |(_, bt)| t < bt) {
                best_enemy = Some((e, t));
            }
        }
    }

    if let Some((e, _)) = best_enemy {
        if let Ok((_, tr, mut h)) = hostiles_q.get_mut(e) {
            h.hp = (h.hp - ATTACK_DAMAGE).max(0.0);
            target.set(h.hp, h.max_hp, "ХИЩНИК");
            info!(target: "ip::combat", "Урон хищнику: {:.0}/{:.0}", h.hp, h.max_hp);

            if h.hp <= 0.0 {
                let base = tr.translation();
                let loot = h.loot;
                let count = h.loot_count;
                for i in 0..count {
                    let a = i as f32 * 1.2;
                    let r = 0.7 + (i % 3) as f32 * 0.2;
                    let pos = base + Vec3::new(a.cos() * r, 0.15, a.sin() * r);
                    commands.spawn((
                        Mesh3d(logs.mesh.clone()),
                        MeshMaterial3d(logs.mat.clone()),
                        Transform::from_translation(pos),
                        WorldItem {
                            kind: loot,
                            amount: 1,
                            pickup_radius: LOOT_PICKUP_RADIUS,
                            spawn_delay: LOOT_SPAWN_DELAY,
                        },
                    ));
                }
                info!(target: "ip::combat", "Хищник убит, лут: {} × {:?}", count, loot);
                let _ = commands.entity(e).try_despawn();
                target.active = false;
            }
            return;
        }
    }

    // 2) Деревья
    let mut best_tree: Option<(Entity, f32)> = None;
    for (e, tr, ch) in trees_q.iter() {
        let base = tr.translation();
        let reach = ATTACK_RANGE + ch.trunk_height;
        let d2 = (base - origin).length_squared();
        if d2 > reach * reach {
            continue;
        }
        if let Some(t) = ray_cylinder(origin, dir, base, ch.trunk_height, ch.trunk_radius) {
            if t <= ATTACK_RANGE && best_tree.map_or(true, |(_, bt)| t < bt) {
                best_tree = Some((e, t));
            }
        }
    }
    if let Some((e, _)) = best_tree {
        if let Ok((_, tr, mut ch)) = trees_q.get_mut(e) {
            ch.hp = (ch.hp - ATTACK_DAMAGE).max(0.0);
            target.set(ch.hp, ch.max_hp, "ДЕРЕВО");
            debug!(target: "ip::combat", "Урон дереву: {:.0}/{:.0}", ch.hp, ch.max_hp);

            if ch.hp <= 0.0 {
                let base = tr.translation();
                let count = ch.log_yield.max(1);
                for i in 0..count {
                    let a = i as f32 * 1.2;
                    let r = 0.9 + (i % 3) as f32 * 0.25;
                    let pos = base + Vec3::new(a.cos() * r, 0.18, a.sin() * r);
                    let rot = Quat::from_rotation_y(a)
                        * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                    commands.spawn((
                        Mesh3d(logs.mesh.clone()),
                        MeshMaterial3d(logs.mat.clone()),
                        Transform::from_translation(pos).with_rotation(rot),
                        WorldItem {
                            kind: ItemKind::Log,
                            amount: 1,
                            pickup_radius: LOOT_PICKUP_RADIUS,
                            spawn_delay: LOOT_SPAWN_DELAY,
                        },
                    ));
                }
                info!(target: "ip::combat", "Дерево срублено, брёвен: {}", count);
                let _ = commands.entity(e).try_despawn();
                target.active = false;
            }
        }
    }
}

// ==================== RAYCAST ====================

fn ray_sphere(origin: Vec3, dir: Vec3, center: Vec3, radius: f32) -> Option<f32> {
    let oc = origin - center;
    let b = oc.dot(dir);
    let c = oc.length_squared() - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    let t1 = -b - sq;
    let t2 = -b + sq;
    if t1 > 0.05 {
        Some(t1)
    } else if t2 > 0.05 {
        Some(t2)
    } else {
        None
    }
}

fn ray_cylinder(origin: Vec3, dir: Vec3, base: Vec3, height: f32, radius: f32) -> Option<f32> {
    let ox = origin.x - base.x;
    let oz = origin.z - base.z;
    let dx = dir.x;
    let dz = dir.z;
    let a = dx * dx + dz * dz;
    if a < 1e-8 {
        return None;
    }
    let b = 2.0 * (ox * dx + oz * dz);
    let c = ox * ox + oz * oz - radius * radius;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return None;
    }
    let sq = disc.sqrt();
    for t in [(-b - sq) / (2.0 * a), (-b + sq) / (2.0 * a)] {
        if t < 0.05 {
            continue;
        }
        let p = origin + dir * t;
        if p.y >= base.y - 0.05 && p.y <= base.y + height + 0.05 {
            return Some(t);
        }
    }
    None
}

// ==================== HUD ====================

fn tick_combat_target(time: Res<Time>, mut target: ResMut<CombatTarget>) {
    if !target.active {
        return;
    }
    target.fade_timer -= time.delta_secs();
    if target.fade_timer <= 0.0 {
        target.active = false;
    }
}

fn reset_combat_target(mut target: ResMut<CombatTarget>) {
    target.active = false;
    target.fade_timer = 0.0;
}

// ==================== АНИМАЦИЯ ====================

fn hostile_anim(
    mut q: Query<
        (&Hostile, &Children),
        (Without<Player>, Without<HostileLeg>, Without<HostileBody>),
    >,
    mut legs: Query<
        (&HostileLeg, &mut Transform),
        (Without<Player>, Without<Hostile>, Without<HostileBody>),
    >,
) {
    for (h, children) in &mut q {
        for child in children.iter() {
            let Ok((leg, mut pivot)) = legs.get_mut(child) else {
                continue;
            };
            let offset = if leg.front == leg.left {
                0.0
            } else {
                std::f32::consts::PI
            };
            let phase = h.anim_phase + offset;
            pivot.rotation = Quat::from_rotation_x(phase.sin() * 0.55);
        }
    }
}

// ==================== ПЛАГИН ====================

pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CombatTarget>()
            .init_resource::<HostileRegistry>()
            .add_message::<PlayerDied>()
            .add_systems(Startup, setup_hostile_assets)
            .add_systems(
                Update,
                (
                    hostile_manager,
                    hostile_ai,
                    player_damage_tick,
                    attack_system,
                    tick_combat_target,
                    hostile_anim,
                )
                    .chain()
                    .in_set(CameraOrderSet::AfterCameraFollow)
                    .run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, handle_player_death)
            .add_systems(OnEnter(GameState::MainMenu), reset_combat_target)
            .add_systems(OnEnter(GameState::Paused), reset_combat_target);
    }
}
