use bevy::input::mouse::MouseMotion;
use bevy::prelude::*;

use crate::inventory::InventoryUiOpen;
use crate::settings::SettingsUiOpen;
use crate::state::GameState;
use crate::world::{SpawnPoint, WorldMap};

pub const PLAYER_HEIGHT: f32 = 1.8;
pub const SEA_LEVEL: f32 = 0.0;

const GRAVITY: f32 = -22.0;
const MOUSE_SENSITIVITY: f32 = 0.0025;

const SWIM_MIN_DEPTH: f32 = 1.25;
const SWIM_TRIGGER: f32 = 0.15;
const SWIM_SURFACE_OFFSET: f32 = 0.45;
const SWIM_SPEED: f32 = 4.0;
const SWIM_UP_SPEED: f32 = 3.0;
const SWIM_DOWN_SPEED: f32 = 2.5;
const SWIM_DRAG: f32 = 2.5;
const OVER_WATER_SPEED_FACTOR: f32 = 0.5;
const CURRENT_SWIM: f32 = 1.5;
const CURRENT_WADE: f32 = 0.35;

const PLAYER_RADIUS: f32 = 0.4;
const GROUND_LIFT: f32 = 0.12;
const GOD_HOVER: f32 = 0.6;

const COLLISION_Y_RANGE: f32 = 4.0;
const GOD_FLY_CLEARANCE: f32 = 3.0;

#[derive(Component)]
pub struct SolidCollider {
    pub radius: f32,
}

#[derive(Component)]
struct PlayerTorso;

#[derive(Component)]
struct PlayerLimb {
    arm: bool,
    offset: f32,
    #[allow(dead_code)]
    side: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedMode {
    Walk,
    Run,
    Sprint,
    God,
}

impl SpeedMode {
    pub fn name(&self) -> &'static str {
        match self {
            SpeedMode::Walk => "Шаг",
            SpeedMode::Run => "Бег",
            SpeedMode::Sprint => "Спринт",
            SpeedMode::God => "Бог",
        }
    }
    pub fn speed(&self) -> f32 {
        match self {
            SpeedMode::Walk => 10.0,
            SpeedMode::Run => 40.0,
            SpeedMode::Sprint => 70.0,
            SpeedMode::God => 200.0,
        }
    }
    pub fn jump(&self) -> f32 {
        match self {
            SpeedMode::Walk => 5.0,
            SpeedMode::Run => 6.0,
            SpeedMode::Sprint => 7.0,
            SpeedMode::God => 60.0,
        }
    }
}

#[derive(Component)]
pub struct Player {
    velocity_y: f32,
    on_ground: bool,
    health: f32,
    max_health: f32,
    stamina: f32,
    max_stamina: f32,
    pub speed_mode: SpeedMode,
    pub current_speed: f32,
    pub anim_phase: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub first_person: bool,
    pub swimming: bool,
}

impl Player {
    pub fn health_ratio(&self) -> f32 {
        if self.max_health > 0.0 {
            self.health / self.max_health
        } else {
            0.0
        }
    }
    pub fn stamina_ratio(&self) -> f32 {
        if self.max_stamina > 0.0 {
            self.stamina / self.max_stamina
        } else {
            0.0
        }
    }

    // === NEW: доступ и мутация для savegame.rs / combat.rs ===

    pub fn health_public(&self) -> f32 {
        self.health
    }
    pub fn stamina_public(&self) -> f32 {
        self.stamina
    }
    pub fn set_health(&mut self, v: f32) {
        self.health = v.clamp(0.0, self.max_health);
    }
    pub fn set_stamina(&mut self, v: f32) {
        self.stamina = v.clamp(0.0, self.max_stamina);
    }
    pub fn set_speed_mode(&mut self, m: SpeedMode) {
        self.speed_mode = m;
    }

    /// Нанести урон. Возвращает `true`, если игрок погиб.
    pub fn damage(&mut self, amount: f32) -> bool {
        self.health = (self.health - amount.max(0.0)).max(0.0);
        self.health <= 0.0
    }
    pub fn heal(&mut self, amount: f32) {
        self.health = (self.health + amount.max(0.0)).min(self.max_health);
    }
}

// ==================== СПАВН ====================

pub fn spawn_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    spawn_point: Res<SpawnPoint>,
    existing: Query<(), With<Player>>,
) {
    if !existing.is_empty() {
        warn!(target: "ip::player", "spawn_player вызван, но игрок уже существует");
        return;
    }

    let skin = materials.add(StandardMaterial {
        base_color: Color::srgb(0.93, 0.78, 0.62),
        perceptual_roughness: 0.7,
        ..default()
    });
    let cloth = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.30, 0.45),
        perceptual_roughness: 0.85,
        ..default()
    });
    let pants = materials.add(StandardMaterial {
        base_color: Color::srgb(0.15, 0.17, 0.25),
        perceptual_roughness: 0.9,
        ..default()
    });
    let eyes = materials.add(StandardMaterial {
        base_color: Color::srgb(0.4, 0.95, 1.0),
        emissive: LinearRgba::new(0.15, 0.9, 1.1, 1.0),
        ..default()
    });

    let torso_mesh = meshes.add(Cuboid::new(0.46, 0.62, 0.28));
    let head_mesh = meshes.add(Sphere::new(0.21).mesh().ico(3).unwrap());
    let eye_mesh = meshes.add(Sphere::new(0.04).mesh().ico(2).unwrap());
    let arm_mesh = meshes.add(Capsule3d::new(0.08, 0.55));
    let leg_mesh = meshes.add(Capsule3d::new(0.11, 0.6));

    let base = spawn_point.0;
    let spawn_pos = Vec3::new(base.x, base.y + PLAYER_HEIGHT * 0.5 + 0.12, base.z);
    info!(
        target: "ip::player",
        "Игрок заспавнен: pos=({:.2},{:.2},{:.2}) hp=100.0 stamina=100.0",
        spawn_pos.x, spawn_pos.y, spawn_pos.z,
    );

    commands
        .spawn((
            Transform::from_translation(spawn_pos),
            Visibility::default(),
            Player {
                velocity_y: 0.0,
                on_ground: true,
                health: 100.0,
                max_health: 100.0,
                stamina: 100.0,
                max_stamina: 100.0,
                speed_mode: SpeedMode::Walk,
                current_speed: 0.0,
                anim_phase: 0.0,
                yaw: 0.0,
                pitch: 0.3,
                first_person: false,
                swimming: false,
            },
        ))
        .with_children(|body| {
            body.spawn((
                Mesh3d(torso_mesh.clone()),
                MeshMaterial3d(cloth.clone()),
                Transform::from_xyz(0.0, 0.28, 0.0),
                PlayerTorso,
            ))
            .with_children(|torso| {
                torso
                    .spawn((
                        Mesh3d(head_mesh.clone()),
                        MeshMaterial3d(skin.clone()),
                        Transform::from_xyz(0.0, 0.45, 0.0),
                    ))
                    .with_children(|head| {
                        head.spawn((
                            Mesh3d(eye_mesh.clone()),
                            MeshMaterial3d(eyes.clone()),
                            Transform::from_xyz(0.075, 0.02, -0.18),
                        ));
                        head.spawn((
                            Mesh3d(eye_mesh.clone()),
                            MeshMaterial3d(eyes.clone()),
                            Transform::from_xyz(-0.075, 0.02, -0.18),
                        ));
                    });
            });

            body.spawn((
                Transform::from_xyz(0.32, 0.52, 0.0),
                PlayerLimb {
                    arm: true,
                    offset: std::f32::consts::PI,
                    side: 1.0,
                },
            ))
            .with_children(|pivot| {
                pivot.spawn((
                    Mesh3d(arm_mesh.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_xyz(0.0, -0.35, 0.0),
                ));
            });
            body.spawn((
                Transform::from_xyz(-0.32, 0.52, 0.0),
                PlayerLimb {
                    arm: true,
                    offset: 0.0,
                    side: -1.0,
                },
            ))
            .with_children(|pivot| {
                pivot.spawn((
                    Mesh3d(arm_mesh.clone()),
                    MeshMaterial3d(cloth.clone()),
                    Transform::from_xyz(0.0, -0.35, 0.0),
                ));
            });

            body.spawn((
                Transform::from_xyz(0.15, 0.0, 0.0),
                PlayerLimb {
                    arm: false,
                    offset: 0.0,
                    side: 1.0,
                },
            ))
            .with_children(|pivot| {
                pivot.spawn((
                    Mesh3d(leg_mesh.clone()),
                    MeshMaterial3d(pants.clone()),
                    Transform::from_xyz(0.0, -0.41, 0.0),
                ));
            });
            body.spawn((
                Transform::from_xyz(-0.15, 0.0, 0.0),
                PlayerLimb {
                    arm: false,
                    offset: std::f32::consts::PI,
                    side: -1.0,
                },
            ))
            .with_children(|pivot| {
                pivot.spawn((
                    Mesh3d(leg_mesh.clone()),
                    MeshMaterial3d(pants.clone()),
                    Transform::from_xyz(0.0, -0.41, 0.0),
                ));
            });
        });
}

fn despawn_player_on_menu(mut commands: Commands, q: Query<Entity, With<Player>>) {
    let count = q.iter().count();
    for e in &q {
        let _ = commands.entity(e).try_despawn();
    }
    if count > 0 {
        info!(target: "ip::player", "Игрок деспавнен при выходе в меню ({} сущ.)", count);
    }
}

// ==================== МЫШЬ ====================

fn mouse_look(
    mut motion: MessageReader<MouseMotion>,
    settings_open: Res<SettingsUiOpen>,
    inventory_open: Res<InventoryUiOpen>,
    mut player_query: Query<&mut Player>,
) {
    if settings_open.0 || inventory_open.0 {
        for _ in motion.read() {}
        return;
    }
    let Ok(mut player) = player_query.single_mut() else {
        return;
    };
    for ev in motion.read() {
        player.yaw += ev.delta.x * MOUSE_SENSITIVITY;
        player.pitch = (player.pitch + ev.delta.y * MOUSE_SENSITIVITY).clamp(-1.2, 1.2);
    }
}

// ==================== ДВИЖЕНИЕ ====================

fn player_movement(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    settings_open: Res<SettingsUiOpen>,
    inventory_open: Res<InventoryUiOpen>,
    mut player_query: Query<(&mut Transform, &mut Player)>,
    map: Res<WorldMap>,
    colliders: Query<(&GlobalTransform, &SolidCollider)>,
) {
    let Ok((mut transform, mut player)) = player_query.single_mut() else {
        return;
    };

    if settings_open.0 || inventory_open.0 {
        player.current_speed = 0.0;
        return;
    }

    let dt = time.delta_secs();

    if keyboard.just_pressed(KeyCode::Digit1) {
        player.speed_mode = SpeedMode::Walk;
    }
    if keyboard.just_pressed(KeyCode::Digit2) {
        player.speed_mode = SpeedMode::Run;
    }
    if keyboard.just_pressed(KeyCode::Digit3) {
        player.speed_mode = SpeedMode::Sprint;
    }
    if keyboard.just_pressed(KeyCode::Digit4) {
        player.speed_mode = SpeedMode::God;
    }
    if keyboard.just_pressed(KeyCode::KeyV) {
        player.first_person = !player.first_person;
    }

    let mode_speed = player.speed_mode.speed();

    let mut input = Vec2::ZERO;
    if keyboard.pressed(KeyCode::KeyW) {
        input.y += 1.0;
    }
    if keyboard.pressed(KeyCode::KeyS) {
        input.y -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyA) {
        input.x -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyD) {
        input.x += 1.0;
    }
    let moving = input != Vec2::ZERO;
    if moving {
        input = input.normalize();
    }

    let forward = Vec3::new(player.yaw.sin(), 0.0, -player.yaw.cos());
    let right = Vec3::new(-forward.z, 0.0, forward.x);
    let wish_dir = (forward * input.y + right * input.x).normalize_or_zero();

    let pos = transform.translation;

    let s = map.sample(pos.x, pos.z);
    let ground = s.elevation;
    let water_surface = s.water_level;

    let can_swim = s.has_water() && s.water_depth >= SWIM_MIN_DEPTH;
    let swimming =
        player.speed_mode != SpeedMode::God && can_swim && pos.y < water_surface - SWIM_TRIGGER;
    player.swimming = swimming;

    let wading = s.has_water() && !swimming;

    let mut speed = mode_speed;
    if wading {
        speed *= OVER_WATER_SPEED_FACTOR;
    }

    let current = Vec3::new(s.flow_dir.x, 0.0, s.flow_dir.y)
        * s.flow
        * if swimming { CURRENT_SWIM } else { CURRENT_WADE };

    let mut horizontal;
    let mut vertical;

    if player.speed_mode == SpeedMode::God {
        let hover_y = ground + PLAYER_HEIGHT * 0.5 + GOD_HOVER;
        let mut v = 0.0;
        if pos.y < hover_y {
            v += (hover_y - pos.y) * 8.0;
        }
        if keyboard.pressed(KeyCode::Space) {
            v += mode_speed * 0.6;
        }
        if keyboard.just_pressed(KeyCode::Space) {
            v += player.speed_mode.jump();
        }
        if keyboard.pressed(KeyCode::ShiftLeft) {
            v -= mode_speed * 0.6;
        }
        horizontal = wish_dir * mode_speed;
        vertical = v;
        player.velocity_y = 0.0;
        player.on_ground = false;
    } else if swimming {
        let fwd3 = Vec3::new(
            player.yaw.sin() * player.pitch.cos(),
            -player.pitch.sin(),
            -player.yaw.cos() * player.pitch.cos(),
        );
        let right3 = Vec3::new(-fwd3.z, 0.0, fwd3.x).normalize_or_zero();
        let wish3 = fwd3 * input.y + right3 * input.x;
        let v3 = wish3 * SWIM_SPEED;

        horizontal = Vec3::new(v3.x, 0.0, v3.z) + current;
        vertical = v3.y;

        let target_y = water_surface - SWIM_SURFACE_OFFSET;
        vertical += (target_y - pos.y).clamp(-1.5, 1.5) * 2.0;

        if keyboard.pressed(KeyCode::Space) {
            vertical = vertical.max(SWIM_UP_SPEED);
        } else if keyboard.pressed(KeyCode::ShiftLeft) {
            vertical = vertical.min(-SWIM_DOWN_SPEED);
        }

        let drag = (1.0 - SWIM_DRAG * dt).clamp(0.0, 1.0);
        horizontal *= drag;

        player.velocity_y = 0.0;
        player.on_ground = false;
    } else {
        if player.on_ground && keyboard.just_pressed(KeyCode::Space) {
            player.velocity_y = player.speed_mode.jump();
            player.on_ground = false;
        }
        player.velocity_y += GRAVITY * dt;
        vertical = player.velocity_y;
        horizontal = wish_dir * (if moving { speed } else { 0.0 });
        if wading {
            horizontal += current;
        }
    }

    let mut new_pos = pos + (horizontal + Vec3::Y * vertical) * dt;

    let elev_at_new = map.sample(new_pos.x, new_pos.z).elevation;
    let flying_high =
        player.speed_mode == SpeedMode::God && (new_pos.y - elev_at_new) > GOD_FLY_CLEARANCE;

    if !flying_high {
        for (col_transform, collider) in &colliders {
            let col_pos = col_transform.translation();
            if (new_pos.y - col_pos.y).abs() > COLLISION_Y_RANGE {
                continue;
            }

            let delta = Vec3::new(new_pos.x - col_pos.x, 0.0, new_pos.z - col_pos.z);
            let min_dist = collider.radius + PLAYER_RADIUS;
            let dist_sq = delta.length_squared();
            if dist_sq < min_dist * min_dist && dist_sq > 1e-6 {
                let push = delta.normalize() * (min_dist - dist_sq.sqrt());
                new_pos.x += push.x;
                new_pos.z += push.z;
            }
        }
    }

    let ns = map.sample(new_pos.x, new_pos.z);

    let support_elev = if swimming || player.speed_mode == SpeedMode::God {
        ns.elevation
    } else {
        let r = PLAYER_RADIUS * 0.8;
        let mut m = ns.elevation;
        for (dx, dz) in [(r, 0.0_f32), (-r, 0.0), (0.0, r), (0.0, -r)] {
            let s = map.sample(new_pos.x + dx, new_pos.z + dz);
            if s.elevation > m {
                m = s.elevation;
            }
        }
        m
    };

    let floor_y = support_elev + PLAYER_HEIGHT * 0.5 + GROUND_LIFT;

    if player.speed_mode != SpeedMode::God {
        if new_pos.y < floor_y {
            new_pos.y = floor_y;
            player.velocity_y = 0.0;
            let still_swimming = ns.has_water()
                && ns.water_depth >= SWIM_MIN_DEPTH
                && new_pos.y < ns.water_level - SWIM_TRIGGER;
            player.on_ground = !still_swimming;
        } else {
            player.on_ground = false;
        }
    } else {
        let god_floor = ns.elevation + PLAYER_HEIGHT * 0.5;
        if new_pos.y < god_floor {
            new_pos.y = god_floor;
        }
    }

    transform.translation = new_pos;
    player.current_speed = horizontal.length();

    player.swimming = player.speed_mode != SpeedMode::God
        && ns.has_water()
        && ns.water_depth >= SWIM_MIN_DEPTH
        && new_pos.y < ns.water_level - SWIM_TRIGGER;
}

// ==================== АНИМАЦИЯ ====================

fn animate_limbs(
    time: Res<Time>,
    settings_open: Res<SettingsUiOpen>,
    inventory_open: Res<InventoryUiOpen>,
    mut player_query: Query<&mut Player>,
    mut limb_query: Query<(&PlayerLimb, &mut Transform)>,
) {
    let Ok(mut player) = player_query.single_mut() else {
        return;
    };
    if settings_open.0 || inventory_open.0 {
        return;
    }

    let speed_factor = player.current_speed / 1.7;
    if player.current_speed > 0.1 {
        player.anim_phase += time.delta_secs() * 8.0 * speed_factor.clamp(0.5, 3.0);
    }
    let phase = player.anim_phase;
    let swing_amp = speed_factor.clamp(0.0, 1.5);

    for (limb, mut transform) in &mut limb_query {
        let swing = phase + limb.offset;
        if limb.arm {
            transform.rotation = Quat::from_rotation_x(swing.sin() * 0.7 * swing_amp);
        } else {
            transform.rotation = Quat::from_rotation_x(-swing.sin() * 0.8 * swing_amp);
        }
    }
}

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_player)
            .add_systems(OnEnter(GameState::MainMenu), despawn_player_on_menu)
            .add_systems(
                Update,
                (mouse_look, player_movement, animate_limbs)
                    .chain()
                    .in_set(crate::camera::CameraOrderSet::BeforeCameraFollow)
                    .run_if(in_state(GameState::Playing)),
            );
    }
}
