//! Вода Kepler-442b.
//!
//! Меньше reflectance, больше roughness — иначе вода превращается
//! в зеркало серого неба. Цвет и alpha насыщенные, чтобы река
//! читалась с берега.

use bevy::asset::RenderAssetUsages;
use bevy::math::{Affine2, Vec2};
use bevy::prelude::*;
use bevy::render::mesh::Indices;
use bevy::render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat};
use noise::{NoiseFn, Perlin};

use crate::graphics::palette::water as wpal;
use crate::player::Player;
use crate::state::GameState;
use crate::world::{WORLD_WATER_EPS, WaterKind, WorldMap};

// ==================== КОНСТАНТЫ ====================

const OCEAN_SIZE: f32 = 2048.0;
const OCEAN_STEP: f32 = 12.0;
const OCEAN_ANCHOR: f32 = 256.0;
const OCEAN_ROWS_PER_FRAME: usize = 24;
const WATER_Y: f32 = 0.0;
const WATER_UV_TILE: f32 = 12.0;
const OCEAN_MIN_DEPTH: f32 = WORLD_WATER_EPS;

// ==================== МАТЕРИАЛЫ ====================

#[derive(Resource)]
pub struct WaterMaterial {
    pub handle: Handle<StandardMaterial>,
    pub lake: Handle<StandardMaterial>,
    pub river: Handle<StandardMaterial>,
    #[allow(dead_code)]
    pub normal: Handle<Image>,
}

#[derive(Component)]
struct OceanLayer;

#[derive(Resource, Default)]
struct OceanBuild {
    anchor: Option<Vec2>,
    row: usize,
    n: usize,
    step: f32,
    wet: Vec<bool>,
    wx: Vec<f32>,
    wz: Vec<f32>,
    done: bool,
}

#[derive(Resource, Default)]
struct WaterScroll {
    time: f32,
}

// ==================== NORMAL TEXTURE (fallback) ====================

const NORMAL_SIZE: usize = 512;
const TAU: f64 = std::f64::consts::TAU;

#[inline]
fn waves(u: f64, v: f64, big: &Perlin, med: &Perlin, fine: &Perlin) -> f64 {
    let torus = |p: &Perlin, cu: f64, su: f64, cv: f64, sv: f64, r: f64| -> f64 {
        p.get([cu * r, su * r, cv * r, sv * r])
    };
    let a1 = u * 5.0 * TAU;
    let b1 = v * 5.0 * TAU;
    let swell = torus(big, a1.cos(), a1.sin(), b1.cos(), b1.sin(), 1.7);
    let a2 = u * 13.0 * TAU;
    let b2 = v * 13.0 * TAU;
    let wave = torus(med, a2.cos(), a2.sin(), b2.cos(), b2.sin(), 2.3);
    let a3 = u * 34.0 * TAU;
    let b3 = v * 34.0 * TAU;
    let chop = torus(fine, a3.cos(), a3.sin(), b3.cos(), b3.sin(), 2.9);
    swell + wave * 0.45 + chop * 0.18
}

fn make_water_normal_texture() -> Image {
    let size = NORMAL_SIZE;
    let mut data = vec![128u8; size * size * 4];
    let big = Perlin::new(7777);
    let med = Perlin::new(7788);
    let fine = Perlin::new(7799);
    let step = 1.0 / size as f64;
    let mut h = vec![0.0f64; size * size];
    for y in 0..size {
        for x in 0..size {
            h[y * size + x] = waves(x as f64 * step, y as f64 * step, &big, &med, &fine);
        }
    }
    let strength = 0.14f64;
    for y in 0..size {
        for x in 0..size {
            let xm = (x + size - 1) % size;
            let xp = (x + 1) % size;
            let ym = (y + size - 1) % size;
            let yp = (y + 1) % size;
            let dhdx = (h[y * size + xp] - h[y * size + xm]) / (2.0 * step);
            let dhdy = (h[yp * size + x] - h[ym * size + x]) / (2.0 * step);
            let nx = -dhdx * strength;
            let ny = -dhdy * strength;
            let len = (nx * nx + ny * ny + 1.0).sqrt();
            let (nx, ny, nz) = (nx / len, ny / len, 1.0 / len);
            let i = (y * size + x) * 4;
            data[i] = ((nx * 0.5 + 0.5) * 255.0) as u8;
            data[i + 1] = ((ny * 0.5 + 0.5) * 255.0) as u8;
            data[i + 2] = ((nz * 0.5 + 0.5) * 255.0) as u8;
            data[i + 3] = 255;
        }
    }
    let mut img = Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );
    img.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        address_mode_w: bevy::image::ImageAddressMode::Repeat,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        ..default()
    });
    img
}

// ==================== SETUP ====================

/// Вода:
///   * БЕЗ base_color_texture — текстура множится и делает воду серой.
///   * roughness 0.35 — полуматовая, ловит мягкий отблеск.
///   * reflectance 0.06 — дефолт, не зеркало.
fn water_mat(
    materials: &mut Assets<StandardMaterial>,
    normal: &Handle<Image>,
    rgba: (f32, f32, f32, f32),
) -> Handle<StandardMaterial> {
    materials.add(StandardMaterial {
        base_color: Color::srgba(rgba.0, rgba.1, rgba.2, rgba.3),
        base_color_texture: None,
        normal_map_texture: Some(normal.clone()),
        perceptual_roughness: 0.35,
        metallic: 0.0,
        reflectance: 0.06,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: false,
        ..default()
    })
}

fn setup_water(
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    server: Res<AssetServer>,
) {
    // Пытаемся загрузить, если нет — процедурный fallback.
    let normal: Handle<Image> = if std::path::Path::new("assets/textures/water_normal.png").exists()
    {
        server.load("textures/water_normal.png")
    } else {
        images.add(make_water_normal_texture())
    };

    let handle = water_mat(&mut materials, &normal, wpal::SURFACE_OCEAN);
    let lake = water_mat(&mut materials, &normal, wpal::SURFACE_LAKE);
    let river = water_mat(&mut materials, &normal, wpal::SURFACE_RIVER);

    commands.insert_resource(WaterMaterial {
        handle,
        lake,
        river,
        normal,
    });
    commands.insert_resource(WaterScroll::default());
    commands.spawn((Transform::IDENTITY, OceanLayer));
}

// ==================== MARCHING SQUARES ====================

struct MSBuilder<'a> {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    wx: &'a [f32],
    wz: &'a [f32],
}

impl<'a> MSBuilder<'a> {
    fn new(wx: &'a [f32], wz: &'a [f32]) -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
            wx,
            wz,
        }
    }

    fn push(&mut self, x: f32, y: f32, z: f32) -> u32 {
        let id = self.positions.len() as u32;
        self.positions.push([x, y, z]);
        self.normals.push([0.0, 1.0, 0.0]);
        self.uvs.push([x / WATER_UV_TILE, z / WATER_UV_TILE]);
        id
    }

    fn corner(&mut self, k: usize, y: f32) -> u32 {
        let x = self.wx[k];
        let z = self.wz[k];
        self.push(x, y, z)
    }

    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    fn build(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs);
        mesh.insert_indices(Indices::U32(self.indices));
        mesh
    }
}

fn ms_edge<'a>(
    mb: &mut MSBuilder<'a>,
    p: usize,
    q: usize,
    depth: &[f32],
    lvl: &[f32],
    wet_threshold: f32,
    y_override: Option<f32>,
) -> u32 {
    let dp = depth[p];
    let dq = depth[q];
    let den = dq - dp;
    let t = if den.abs() < 1e-6 {
        0.5
    } else {
        ((wet_threshold - dp) / den).clamp(0.0, 1.0)
    };
    let x = mb.wx[p] + (mb.wx[q] - mb.wx[p]) * t;
    let z = mb.wz[p] + (mb.wz[q] - mb.wz[p]) * t;
    let y = y_override.unwrap_or_else(|| if dp > wet_threshold { lvl[p] } else { lvl[q] });
    mb.push(x, y, z)
}

fn build_water_ms(
    depth: &[f32],
    lvl: &[f32],
    wx: &[f32],
    wz: &[f32],
    n: usize,
    wet_threshold: f32,
    y_override: Option<f32>,
) -> Option<Mesh> {
    let nn = n + 1;
    let mut mb = MSBuilder::new(wx, wz);

    for j in 0..n {
        for i in 0..n {
            let a = j * nn + i;
            let b = a + 1;
            let c = a + nn;
            let d = c + 1;

            let wa = depth[a] > wet_threshold;
            let wb = depth[b] > wet_threshold;
            let wc = depth[c] > wet_threshold;
            let wd = depth[d] > wet_threshold;
            let case = wa as u8 | ((wb as u8) << 1) | ((wc as u8) << 2) | ((wd as u8) << 3);
            if case == 0 {
                continue;
            }

            let mut v: [Option<u32>; 8] = [None; 8];

            let y_corner = |k: usize| -> f32 { if let Some(y) = y_override { y } else { lvl[k] } };

            macro_rules! ca {
                () => {
                    *v[0].get_or_insert_with(|| mb.corner(a, y_corner(a)))
                };
            }
            macro_rules! cb {
                () => {
                    *v[1].get_or_insert_with(|| mb.corner(b, y_corner(b)))
                };
            }
            macro_rules! cc {
                () => {
                    *v[2].get_or_insert_with(|| mb.corner(c, y_corner(c)))
                };
            }
            macro_rules! cd {
                () => {
                    *v[3].get_or_insert_with(|| mb.corner(d, y_corner(d)))
                };
            }
            macro_rules! ct {
                () => {
                    *v[4].get_or_insert_with(|| {
                        ms_edge(&mut mb, a, b, depth, lvl, wet_threshold, y_override)
                    })
                };
            }
            macro_rules! cr {
                () => {
                    *v[5].get_or_insert_with(|| {
                        ms_edge(&mut mb, b, d, depth, lvl, wet_threshold, y_override)
                    })
                };
            }
            macro_rules! cbtm {
                () => {
                    *v[6].get_or_insert_with(|| {
                        ms_edge(&mut mb, c, d, depth, lvl, wet_threshold, y_override)
                    })
                };
            }
            macro_rules! cl {
                () => {
                    *v[7].get_or_insert_with(|| {
                        ms_edge(&mut mb, a, c, depth, lvl, wet_threshold, y_override)
                    })
                };
            }

            match case {
                1 => {
                    let a_ = ca!();
                    let t = ct!();
                    let l = cl!();
                    mb.tri(a_, t, l);
                }
                2 => {
                    let b_ = cb!();
                    let t = ct!();
                    let r = cr!();
                    mb.tri(b_, r, t);
                }
                3 => {
                    let a_ = ca!();
                    let b_ = cb!();
                    let r = cr!();
                    let l = cl!();
                    mb.tri(a_, b_, r);
                    mb.tri(a_, r, l);
                }
                4 => {
                    let c_ = cc!();
                    let l = cl!();
                    let btm = cbtm!();
                    mb.tri(c_, l, btm);
                }
                5 => {
                    let a_ = ca!();
                    let c_ = cc!();
                    let t = ct!();
                    let btm = cbtm!();
                    mb.tri(a_, t, btm);
                    mb.tri(a_, btm, c_);
                }
                6 => {
                    let b_ = cb!();
                    let c_ = cc!();
                    let t = ct!();
                    let r = cr!();
                    let btm = cbtm!();
                    let l = cl!();
                    mb.tri(b_, r, t);
                    mb.tri(c_, l, btm);
                }
                7 => {
                    let a_ = ca!();
                    let b_ = cb!();
                    let c_ = cc!();
                    let r = cr!();
                    let btm = cbtm!();
                    mb.tri(a_, b_, r);
                    mb.tri(a_, r, btm);
                    mb.tri(a_, btm, c_);
                }
                8 => {
                    let d_ = cd!();
                    let r = cr!();
                    let btm = cbtm!();
                    mb.tri(d_, btm, r);
                }
                9 => {
                    let a_ = ca!();
                    let d_ = cd!();
                    let t = ct!();
                    let r = cr!();
                    let btm = cbtm!();
                    let l = cl!();
                    mb.tri(a_, t, l);
                    mb.tri(d_, btm, r);
                }
                10 => {
                    let b_ = cb!();
                    let d_ = cd!();
                    let t = ct!();
                    let btm = cbtm!();
                    mb.tri(t, b_, d_);
                    mb.tri(t, d_, btm);
                }
                11 => {
                    let a_ = ca!();
                    let b_ = cb!();
                    let d_ = cd!();
                    let btm = cbtm!();
                    let l = cl!();
                    mb.tri(a_, b_, d_);
                    mb.tri(a_, d_, btm);
                    mb.tri(a_, btm, l);
                }
                12 => {
                    let c_ = cc!();
                    let d_ = cd!();
                    let l = cl!();
                    let r = cr!();
                    mb.tri(l, r, d_);
                    mb.tri(l, d_, c_);
                }
                13 => {
                    let a_ = ca!();
                    let c_ = cc!();
                    let d_ = cd!();
                    let t = ct!();
                    let r = cr!();
                    mb.tri(a_, t, r);
                    mb.tri(a_, r, d_);
                    mb.tri(a_, d_, c_);
                }
                14 => {
                    let b_ = cb!();
                    let c_ = cc!();
                    let d_ = cd!();
                    let t = ct!();
                    let l = cl!();
                    mb.tri(t, b_, d_);
                    mb.tri(t, d_, c_);
                    mb.tri(t, c_, l);
                }
                15 => {
                    let a_ = ca!();
                    let b_ = cb!();
                    let c_ = cc!();
                    let d_ = cd!();
                    mb.tri(a_, b_, d_);
                    mb.tri(a_, d_, c_);
                }
                _ => {}
            }
        }
    }

    if mb.is_empty() {
        return None;
    }
    Some(mb.build())
}

// ==================== ОБНОВЛЕНИЕ ====================

fn ocean_follow(
    mut commands: Commands,
    player_q: Query<&GlobalTransform, With<Player>>,
    ocean_q: Query<(Entity, Option<&Mesh3d>), With<OceanLayer>>,
    map: Res<WorldMap>,
    water_mat: Res<WaterMaterial>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut build: ResMut<OceanBuild>,
) {
    let Ok(pt) = player_q.single() else { return };
    let cx = (pt.translation().x / OCEAN_ANCHOR).round() * OCEAN_ANCHOR;
    let cz = (pt.translation().z / OCEAN_ANCHOR).round() * OCEAN_ANCHOR;
    let anchor = Vec2::new(cx, cz);

    let need_new = match build.anchor {
        Some(a) => (a.x - cx).abs() > 0.5 || (a.y - cz).abs() > 0.5,
        None => true,
    };
    if need_new {
        let n = ((OCEAN_SIZE / OCEAN_STEP).round() as usize).max(1);
        let nn = n + 1;
        *build = OceanBuild {
            anchor: Some(anchor),
            row: 0,
            n,
            step: OCEAN_SIZE / n as f32,
            wet: vec![false; nn * nn],
            wx: vec![0.0; nn * nn],
            wz: vec![0.0; nn * nn],
            done: false,
        };
    }

    if build.done {
        return;
    }

    let n = build.n;
    let nn = n + 1;
    let half = OCEAN_SIZE * 0.5;
    let anchor = build.anchor.unwrap();
    let step = build.step;
    let end = (build.row + OCEAN_ROWS_PER_FRAME).min(nn);
    for j in build.row..end {
        for i in 0..nn {
            let x = anchor.x - half + i as f32 * step;
            let z = anchor.y - half + j as f32 * step;
            let s = map.sample(x, z);
            let idx = j * nn + i;
            build.wx[idx] = x;
            build.wz[idx] = z;
            build.wet[idx] = s.has_water()
                && s.water_kind == WaterKind::Ocean
                && s.water_depth > OCEAN_MIN_DEPTH;
        }
    }
    build.row = end;
    if end < nn {
        return;
    }

    let Ok((e, old_mesh)) = ocean_q.single() else {
        return;
    };
    if let Some(old) = old_mesh {
        meshes.remove(&old.0);
        commands.entity(e).remove::<Mesh3d>();
        commands
            .entity(e)
            .remove::<MeshMaterial3d<StandardMaterial>>();
    }

    let depth: Vec<f32> = build
        .wet
        .iter()
        .map(|&w| if w { 1.0 } else { 0.0 })
        .collect();
    let lvl: Vec<f32> = vec![WATER_Y; nn * nn];
    if let Some(m) = build_water_ms(&depth, &lvl, &build.wx, &build.wz, n, 0.5, Some(WATER_Y)) {
        let mh = meshes.add(m);
        commands.entity(e).insert(Mesh3d(mh));
        commands
            .entity(e)
            .insert(MeshMaterial3d(water_mat.handle.clone()));
    }

    build.done = true;
}

fn scroll_water_uv(
    time: Res<Time>,
    mat: Res<WaterMaterial>,
    mut scroll: ResMut<WaterScroll>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    scroll.time += time.delta_secs();
    let t = scroll.time;
    let off = Vec2::new(
        (t * 0.030).sin() * 0.15 + t * 0.010,
        (t * 0.023).cos() * 0.12 + t * 0.014,
    );
    let aff = Affine2::from_translation(off);
    for h in [&mat.handle, &mat.lake, &mat.river] {
        if let Some(mut m) = mats.get_mut(h) {
            m.uv_transform = aff;
        }
    }
}

fn clear_ocean_on_menu(
    mut commands: Commands,
    mut build: ResMut<OceanBuild>,
    ocean_q: Query<(Entity, Option<&Mesh3d>), With<OceanLayer>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if let Ok((e, mesh)) = ocean_q.single() {
        if let Some(m) = mesh {
            meshes.remove(&m.0);
            commands.entity(e).remove::<Mesh3d>();
            commands
                .entity(e)
                .remove::<MeshMaterial3d<StandardMaterial>>();
        }
    }
    *build = OceanBuild::default();
}

// ==================== ПЛАГИН ====================

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OceanBuild>()
            .init_resource::<WaterScroll>()
            .add_systems(Startup, setup_water)
            .add_systems(OnEnter(GameState::MainMenu), clear_ocean_on_menu)
            .add_systems(
                Update,
                (ocean_follow, scroll_water_uv).run_if(in_state(GameState::Playing)),
            );
    }
}

// ==================== ПУБЛИЧНЫЙ API ====================

pub(crate) fn build_water_mesh_shared(
    depth: &[f32],
    lvl: &[f32],
    wx: &[f32],
    wz: &[f32],
    n: usize,
    wet_threshold: f32,
) -> Option<Mesh> {
    build_water_ms(depth, lvl, wx, wz, n, wet_threshold, None)
}
