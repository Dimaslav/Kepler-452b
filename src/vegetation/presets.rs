//! Меши и материалы растительности. Все цвета — из `graphics::palette`.

use std::path::Path;

use bevy::prelude::*;

use crate::graphics::palette::vegetation as vpal;
use crate::vegetation_shapes as shapes;

use super::tuning::TreeTuning;

#[derive(Resource)]
pub struct VegPresets {
    pub foliage_blob_lo: Handle<Mesh>,
    pub foliage_blob_hi: Handle<Mesh>,
    pub foliage_cone_lo: Handle<Mesh>,
    pub foliage_cone_hi: Handle<Mesh>,

    pub bark_mat: Handle<StandardMaterial>,
    pub bark_litho_mat: Handle<StandardMaterial>,

    pub leaves_mat: Handle<StandardMaterial>,
    pub leaves_mat_normal: Handle<StandardMaterial>,
    pub leaves_mat_warm: Handle<StandardMaterial>,
    pub leaves_mat_dark: Handle<StandardMaterial>,
    pub leaves_mat_light: Handle<StandardMaterial>,

    pub(super) cushion_mesh: Handle<Mesh>,
    pub(super) cushion_mat: Handle<StandardMaterial>,
    pub(super) succulent_mesh: Handle<Mesh>,
    pub(super) succulent_mat: Handle<StandardMaterial>,
    pub(super) glowbush_mesh: Handle<Mesh>,
    pub(super) glowbush_mat: Handle<StandardMaterial>,
    pub(super) moss_blade_mesh: Handle<Mesh>,
    pub(super) moss_mat: Handle<StandardMaterial>,
    pub(super) rosette_mesh: Handle<Mesh>,
    pub(super) rosette_mat: Handle<StandardMaterial>,
    pub(super) pad_mesh: Handle<Mesh>,
    pub(super) pad_mat: Handle<StandardMaterial>,
    pub(super) chem_stem_mesh: Handle<Mesh>,
    pub(super) chem_cap_mesh: Handle<Mesh>,
    pub(super) chem_stem_mat: Handle<StandardMaterial>,
    pub(super) chem_cap_mat: Handle<StandardMaterial>,
    pub(super) lumi_stem_mesh: Handle<Mesh>,
    pub(super) lumi_cap_mesh: Handle<Mesh>,
    pub(super) lumi_stem_mat: Handle<StandardMaterial>,
    pub(super) lumi_cap_mat: Handle<StandardMaterial>,
    pub(super) rock_mesh_a: Handle<Mesh>,
    pub(super) rock_mesh_b: Handle<Mesh>,
    pub(super) rock_mesh_c: Handle<Mesh>,
    pub(super) rock_mat: Handle<StandardMaterial>,

    pub(super) fern_mesh: Handle<Mesh>,
    pub(super) fern_mat: Handle<StandardMaterial>,

    // ============ DEBRIS ============
    pub(super) fallen_trunk_a: Handle<Mesh>,
    pub(super) fallen_trunk_b: Handle<Mesh>,
    pub(super) stump_mesh: Handle<Mesh>,
    pub(super) root_arc_mesh: Handle<Mesh>,
    pub(super) deadwood_mat: Handle<StandardMaterial>,

    pub(super) far_trunk_mesh: Handle<Mesh>,
    pub(super) far_crown_mesh: Handle<Mesh>,
    pub(super) far_foliage_mat: Handle<StandardMaterial>,
    pub(super) far_crown_cold_mesh: Handle<Mesh>,
    pub(super) far_foliage_mat_cold: Handle<StandardMaterial>,
    pub(super) far_bark_mat: Handle<StandardMaterial>,

    pub tuning: TreeTuning,
}

fn tex_or(server: &AssetServer, path: &str, fallback: &Handle<Image>) -> Handle<Image> {
    if Path::new("assets").join(path).exists() {
        server.load(path.to_string())
    } else {
        fallback.clone()
    }
}

/// Единый конструктор листвы. Работает от sRGB-палитры — так
/// растительность автоматически синхронизирована с новой
/// цветовой схемой.
fn make_leaf_mat(tex: Option<&Handle<Image>>, c: Vec3) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(c.x, c.y, c.z),
        base_color_texture: tex.cloned(),
        perceptual_roughness: 0.85,
        metallic: 0.0,
        reflectance: 0.04,
        cull_mode: None,
        ..default()
    }
}

fn make_bark_mat(tex: &Handle<Image>, c: Vec3, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgb(c.x, c.y, c.z),
        base_color_texture: Some(tex.clone()),
        perceptual_roughness: roughness,
        metallic: 0.0,
        reflectance: 0.03,
        cull_mode: Some(bevy::render::render_resource::Face::Back),
        ..default()
    }
}

pub(super) fn setup_presets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    tuning: Res<TreeTuning>,
    server: Res<AssetServer>,
) {
    let bark_tex: Handle<Image> = server.load("textures/bark.png");
    let bark_litho_tex: Handle<Image> = server.load("textures/bark_lithodendron.png");
    let leaves_tex: Handle<Image> = server.load("textures/leaves.png");
    let rock_tex: Handle<Image> = server.load("textures/rock.png");
    let _crystal_stem = tex_or(&server, "textures/stem_crystallophytum.png", &bark_tex);
    let nymphaea_stem = tex_or(&server, "textures/stem_nymphaea.png", &bark_tex);

    // ============ CROWN BLOBS ============
    let foliage_blob_lo = shapes::displaced_icosphere(&mut meshes, 1.0, 3, 0.28, 0x51A1);
    let foliage_blob_hi = shapes::displaced_icosphere(&mut meshes, 1.0, 3, 0.22, 0x51A2);
    let foliage_cone_lo = shapes::tapered_trunk(&mut meshes, 1.0, 0.06, 1.0, 14);
    let foliage_cone_hi = shapes::tapered_trunk(&mut meshes, 0.75, 0.06, 0.85, 14);

    // ============ BARK ============
    let bark_mat = materials.add(make_bark_mat(&bark_tex, vpal::BARK, 0.88));
    let bark_litho_mat = materials.add(make_bark_mat(&bark_litho_tex, vpal::BARK_LITHO, 0.92));

    // ============ LEAVES ============
    // Пять оттенков, чтобы деревья в одном лесу читались разнообразно.
    let leaves_mat = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::LEAVES_MAIN));
    let leaves_mat_normal = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::LEAVES_COLD));
    let leaves_mat_warm = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::LEAVES_WARM));
    let leaves_mat_dark = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::LEAVES_DARK));
    let leaves_mat_light = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::LEAVES_LIGHT));

    // ============ КУСТЫ ============
    let cushion_mesh = shapes::bush_cluster(&mut meshes, 0.55, 3, 0.32, 0xB055, 5, 0.65, 0.75);
    let cushion_mat = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::CUSHION));

    let succulent_mesh = shapes::bush_cluster(&mut meshes, 0.42, 3, 0.24, 0xCA01, 6, 0.85, 0.55);
    let succulent_mat = materials.add(make_leaf_mat(None, vpal::SUCCULENT));

    let glowbush_mesh = shapes::bush_cluster(&mut meshes, 0.50, 3, 0.28, 0x1C1F, 4, 0.55, 0.85);
    let glowbush_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::GLOWBUSH.x, vpal::GLOWBUSH.y, vpal::GLOWBUSH.z),
        emissive: LinearRgba::new(0.95, 0.28, 0.06, 1.0),
        perceptual_roughness: 0.85,
        cull_mode: None,
        ..default()
    });

    // ============ МОХ / РОЗЕТКИ ============
    let moss_blade_mesh = shapes::grass_blade_mesh(&mut meshes);
    let moss_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::MOSS_BLADE.x, vpal::MOSS_BLADE.y, vpal::MOSS_BLADE.z),
        perceptual_roughness: 0.90,
        cull_mode: None,
        ..default()
    });

    let rosette_mesh = shapes::displaced_icosphere(&mut meshes, 0.22, 2, 0.22, 0x5050);
    let rosette_mat = materials.add(make_leaf_mat(None, vpal::ROSETTE));

    // ПЛАВУЧИЙ ЛЕС
    let pad_mesh = shapes::displaced_icosphere(&mut meshes, 0.55, 2, 0.15, 0x4E4E);
    let pad_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.26, 0.40, 0.22),
        base_color_texture: Some(nymphaea_stem),
        perceptual_roughness: 0.85,
        cull_mode: None,
        ..default()
    });

    // ============ ПАПОРОТНИК ============
    let fern_mesh = shapes::fern_frond_mesh(&mut meshes, 0.9);
    let fern_mat = materials.add(make_leaf_mat(None, vpal::FERN));

    // ============ ГРИБЫ ============
    let chem_stem_mesh = meshes.add(Cylinder::new(0.10, 0.5).mesh().resolution(6));
    let chem_cap_mesh = shapes::displaced_icosphere(&mut meshes, 0.42, 2, 0.18, 0x0605);
    let chem_stem_mat = materials.add(make_leaf_mat(None, vpal::CHEM_STEM));
    let chem_cap_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::CHEM_CAP.x, vpal::CHEM_CAP.y, vpal::CHEM_CAP.z),
        emissive: LinearRgba::new(0.30, 0.12, 0.02, 1.0),
        perceptual_roughness: 0.85,
        cull_mode: None,
        ..default()
    });

    let lumi_stem_mesh = meshes.add(Cylinder::new(0.04, 0.25).mesh().resolution(5));
    let lumi_cap_mesh = shapes::displaced_icosphere(&mut meshes, 0.15, 1, 0.15, 0x0606);
    let lumi_stem_mat = materials.add(make_leaf_mat(None, vpal::LUMI_STEM));
    let lumi_cap_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::LUMI_CAP.x, vpal::LUMI_CAP.y, vpal::LUMI_CAP.z),
        emissive: LinearRgba::new(1.80, 0.60, 0.10, 1.0),
        perceptual_roughness: 0.75,
        cull_mode: None,
        ..default()
    });

    // ============ КАМНИ ============
    let rock_mesh_a = shapes::rock_blob(&mut meshes, 0.7, 2, 0.38, 0x0CC1);
    let rock_mesh_b = shapes::rock_blob(&mut meshes, 0.8, 1, 0.30, 0x0CC2);
    let rock_mesh_c = shapes::rock_blob(&mut meshes, 0.6, 2, 0.45, 0x0CC3);
    let rock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::ROCK.x, vpal::ROCK.y, vpal::ROCK.z),
        base_color_texture: Some(rock_tex),
        perceptual_roughness: 0.95,
        ..default()
    });

    // ============ DEBRIS ============
    let fallen_trunk_a = shapes::fallen_trunk_mesh(&mut meshes, 0.22, 3.5, 0xDEAD_A001);
    let fallen_trunk_b = shapes::fallen_trunk_mesh(&mut meshes, 0.28, 4.5, 0xDEAD_A002);
    let stump_mesh = shapes::stump_mesh(&mut meshes, 0.30, 0.55, 0xDEAD_A003);
    let root_arc_mesh = shapes::root_arc_mesh(&mut meshes, 1.6, 0.16, 0xDEAD_A004);
    let deadwood_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::DEADWOOD.x, vpal::DEADWOOD.y, vpal::DEADWOOD.z),
        perceptual_roughness: 0.95,
        ..default()
    });

    // ============ FAR LOD ============
    let far_trunk = shapes::tapered_trunk(&mut meshes, 0.45, 0.22, 12.0, 6);
    let far_crown = shapes::displaced_icosphere(&mut meshes, 4.2, 1, 0.25, 0xFA11);
    let far_cone = shapes::tapered_trunk(&mut meshes, 3.6, 0.25, 9.5, 8);
    let far_foliage_mat = materials.add(make_leaf_mat(Some(&leaves_tex), vpal::FAR_FOLIAGE));
    let far_foliage_mat_cold =
        materials.add(make_leaf_mat(Some(&leaves_tex), vpal::FAR_FOLIAGE_COLD));
    let far_bark_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(vpal::BARK_FAR.x, vpal::BARK_FAR.y, vpal::BARK_FAR.z),
        base_color_texture: Some(bark_tex.clone()),
        perceptual_roughness: 0.95,
        ..default()
    });

    if Path::new("assets/models/fungodendron.glb").exists() {
        info!(
            "Fungodendron: GLB найден, но загрузка отключена \
             (API сцен Bevy 0.19). Используется процедурный вариант."
        );
    }

    commands.insert_resource(VegPresets {
        foliage_blob_lo,
        foliage_blob_hi,
        foliage_cone_lo,
        foliage_cone_hi,
        bark_mat,
        bark_litho_mat,
        leaves_mat,
        leaves_mat_normal,
        leaves_mat_warm,
        leaves_mat_dark,
        leaves_mat_light,
        cushion_mesh,
        cushion_mat,
        succulent_mesh,
        succulent_mat,
        glowbush_mesh,
        glowbush_mat,
        moss_blade_mesh,
        moss_mat,
        rosette_mesh,
        rosette_mat,
        pad_mesh,
        pad_mat,
        fern_mesh,
        fern_mat,
        chem_stem_mesh,
        chem_cap_mesh,
        chem_stem_mat,
        chem_cap_mat,
        lumi_stem_mesh,
        lumi_cap_mesh,
        lumi_stem_mat,
        lumi_cap_mat,
        rock_mesh_a,
        rock_mesh_b,
        rock_mesh_c,
        rock_mat,
        fallen_trunk_a,
        fallen_trunk_b,
        stump_mesh,
        root_arc_mesh,
        deadwood_mat,
        far_trunk_mesh: far_trunk,
        far_crown_mesh: far_crown,
        far_foliage_mat,
        far_crown_cold_mesh: far_cone,
        far_foliage_mat_cold,
        far_bark_mat,
        tuning: (*tuning).clone(),
    });
}
