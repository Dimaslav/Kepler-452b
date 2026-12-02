//! Настройки графики: пресеты, UI-оверлей (F2), применение к камере.
//!
//! Единая точка входа — `apply_graphics`. Она ловит любое изменение
//! `GraphicsSettings` и приводит камеру/окружение к нужному состоянию.
//!
//! ВАЖНО: значения Bloom/Vignette здесь синхронизированы с
//! `camera::setup_cameras`. Если меняешь один — поменяй и второй.

use bevy::light::DirectionalLightShadowMap;
use bevy::pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
use bevy::picking::hover::Hovered;
use bevy::post_process::bloom::{Bloom, BloomCompositeMode};
use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;
use bevy::window::{
    CursorGrabMode, CursorOptions, MonitorSelection, PresentMode, PrimaryWindow,
    VideoModeSelection, WindowMode,
};

use crate::camera::{FAR_CLIP, MainCamera, NEAR_CLIP};
use crate::state::GameState;

// ==================== ПОСТ-ОБРАБОТКА (синхр. с camera.rs) ====================

/// Значения Bloom, согласованные с `camera::setup_cameras`.
pub mod postfx {
    pub const BLOOM_INTENSITY: f32 = 0.14;
    pub const BLOOM_LOW_FREQ_BOOST: f32 = 0.55;
    pub const BLOOM_LOW_FREQ_CURVATURE: f32 = 0.85;
    pub const BLOOM_HIGH_PASS: f32 = 1.0;

    pub const SSAO_QUALITY: u8 = 1; // 0=Low, 1=Medium, 2=High, 3=Ultra

    pub const VFOG_STEP_COUNT: u32 = 48;
    pub const VFOG_JITTER: f32 = 0.35;
    pub const VFOG_AMBIENT_INTENSITY: f32 = 0.18;
}

// ==================== РЕСУРСЫ ====================

#[derive(Resource, Clone, Copy)]
pub struct FogFar(pub f32);

#[derive(Resource, Clone, Copy)]
pub struct FogEnabled(pub bool);

#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingsUiOpen(pub bool);

// ==================== НАСТРОЙКИ ====================

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShadowQuality {
    Off,
    Medium,
    High,
}

impl ShadowQuality {
    fn label(&self) -> &'static str {
        match self {
            ShadowQuality::Off => "Выключены",
            ShadowQuality::Medium => "Средние (2048)",
            ShadowQuality::High => "Высокие (4096)",
        }
    }
    fn next(&self) -> Self {
        match self {
            ShadowQuality::Off => ShadowQuality::Medium,
            ShadowQuality::Medium => ShadowQuality::High,
            ShadowQuality::High => ShadowQuality::Off,
        }
    }
    fn map_size(&self) -> usize {
        match self {
            ShadowQuality::Off => 1024,
            ShadowQuality::Medium => 2048,
            ShadowQuality::High => 4096,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Resource)]
pub struct GraphicsSettings {
    pub bloom: bool,
    pub ssao: bool,
    pub volumetric_fog: bool,
    pub shadows: ShadowQuality,
    pub fov_deg: f32,
    pub fog: bool,
    pub fog_far: f32,
    pub vsync: bool,
    pub fullscreen: bool,
    pub preset_index: u8,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            bloom: true,
            ssao: true,
            volumetric_fog: true,
            shadows: ShadowQuality::High,
            // FOV 78° — естественнее для открытого мира;
            // 75° давало «туннельный» эффект на Kepler-442b.
            fov_deg: 78.0,
            fog: true,
            // 550 м вместо 450 — дистанция читаемости дальних гор.
            fog_far: 550.0,
            vsync: true,
            fullscreen: false,
            preset_index: 2,
        }
    }
}

impl GraphicsSettings {
    pub fn apply_preset(&mut self, preset: &str) {
        let fov = self.fov_deg;
        let fullscreen = self.fullscreen;
        let vsync = self.vsync;
        let preset_index: u8 = match preset {
            "low" => 0,
            "medium" => 1,
            "high" => 2,
            _ => 3,
        };
        *self = match preset {
            "low" => Self {
                bloom: false,
                ssao: false,
                volumetric_fog: false,
                shadows: ShadowQuality::Off,
                fov_deg: fov,
                fog: true,
                fog_far: 280.0,
                vsync,
                fullscreen,
                preset_index,
            },
            "medium" => Self {
                bloom: true,
                ssao: false,
                volumetric_fog: false,
                shadows: ShadowQuality::Medium,
                fov_deg: fov,
                fog: true,
                fog_far: 380.0,
                vsync,
                fullscreen,
                preset_index,
            },
            "high" => Self {
                bloom: true,
                ssao: true,
                volumetric_fog: true,
                shadows: ShadowQuality::High,
                fov_deg: fov,
                fog: true,
                fog_far: 550.0,
                vsync,
                fullscreen,
                preset_index,
            },
            _ => Self {
                bloom: true,
                ssao: true,
                volumetric_fog: true,
                shadows: ShadowQuality::High,
                fov_deg: fov,
                fog: true,
                fog_far: 900.0,
                vsync,
                fullscreen,
                preset_index,
            },
        };
    }

    fn cycle_preset(&mut self) {
        let next = (self.preset_index + 1) % 4;
        let name = match next {
            0 => "low",
            1 => "medium",
            2 => "high",
            _ => "ultra",
        };
        self.apply_preset(name);
    }

    fn preset_label(&self) -> &'static str {
        match self.preset_index {
            0 => "Низкие",
            1 => "Средние",
            2 => "Высокие",
            _ => "Ультра",
        }
    }
}

/// Снимок применённых настроек, чтобы не дёргать рендер каждый кадр.
#[derive(Clone, Copy, PartialEq, Debug)]
struct AppliedSnap {
    bloom: bool,
    ssao: bool,
    vfog: bool,
    shadows: ShadowQuality,
    fov: f32,
    fog: bool,
    fog_far: f32,
    vsync: bool,
    fullscreen: bool,
}

// ==================== UI ====================

#[derive(Component)]
struct SettingsRoot;

#[derive(Clone, Copy, PartialEq, Component)]
enum SetBtn {
    Preset,
    Bloom,
    Ssao,
    VolFog,
    Shadows,
    FovMinus,
    FovPlus,
    FogOn,
    FogMinus,
    FogPlus,
    Vsync,
    Fullscreen,
    Close,
}

#[derive(Component)]
struct SetLabel(SetBtn);

const COL_IDLE: Color = Color::srgba(0.05, 0.07, 0.10, 0.85);
const COL_HOVER: Color = Color::srgba(0.20, 0.16, 0.08, 0.95);
const COL_PRESSED: Color = Color::srgba(0.35, 0.25, 0.10, 1.0);
const COL_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.45);

fn row_label(parent: &mut ChildSpawnerCommands, label: &str, font: &Handle<Font>) {
    parent.spawn((
        Text::new(label.to_string()),
        TextFont {
            font: FontSource::Handle(font.clone()),
            font_size: FontSize::Px(16.0),
            ..default()
        },
        TextColor(Color::srgb(0.85, 0.88, 0.95)),
    ));
}

fn button(
    parent: &mut ChildSpawnerCommands,
    btn: SetBtn,
    label: &str,
    font: &Handle<Font>,
    width: f32,
    dynamic_label: bool,
) {
    parent
        .spawn((
            Button,
            Node {
                width: Val::Px(width),
                height: Val::Px(32.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(COL_IDLE),
            BorderColor::all(COL_BORDER),
            btn,
        ))
        .with_children(|b| {
            let mut text_cmds = b.spawn((
                Text::new(label.to_string()),
                TextFont {
                    font: FontSource::Handle(font.clone()),
                    font_size: FontSize::Px(15.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            if dynamic_label {
                text_cmds.insert(SetLabel(btn));
            }
        });
}

fn value_row(
    panel: &mut ChildSpawnerCommands,
    name: &str,
    font: &Handle<Font>,
    minus: SetBtn,
    plus: SetBtn,
) {
    panel
        .spawn(Node {
            column_gap: Val::Px(10.0),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            row_label(r, name, font);
            button(r, minus, "−", font, 48.0, false);
            button(r, plus, "+", font, 48.0, false);
            r.spawn((
                Node {
                    width: Val::Px(110.0),
                    height: Val::Px(32.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(COL_IDLE),
                BorderColor::all(COL_BORDER),
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("—"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(15.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    SetLabel(plus),
                ));
            });
        });
}

fn toggle_row(panel: &mut ChildSpawnerCommands, name: &str, font: &Handle<Font>, btn: SetBtn) {
    panel
        .spawn(Node {
            column_gap: Val::Px(10.0),
            align_items: AlignItems::Center,
            ..default()
        })
        .with_children(|r| {
            row_label(r, name, font);
            button(r, btn, "—", font, 220.0, true);
        });
}

fn setup_settings_ui(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");
    debug!(target: "ip::settings", "UI настроек графики создан");

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            Visibility::Hidden,
            SettingsRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    padding: UiRect::all(Val::Px(18.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.08, 0.12, 0.95)),
                BorderColor::all(COL_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("НАСТРОЙКИ ГРАФИКИ  (F2 — закрыть)"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(22.0),
                        ..default()
                    },
                    TextColor(Color::srgb(1.0, 0.78, 0.35)),
                ));

                toggle_row(panel, "Пресет:", &font, SetBtn::Preset);
                toggle_row(panel, "Bloom (свечение):", &font, SetBtn::Bloom);
                toggle_row(panel, "SSAO (тени складок):", &font, SetBtn::Ssao);
                toggle_row(panel, "Объёмный туман:", &font, SetBtn::VolFog);
                toggle_row(panel, "Тени:", &font, SetBtn::Shadows);
                value_row(
                    panel,
                    "Обзор (FOV):",
                    &font,
                    SetBtn::FovMinus,
                    SetBtn::FovPlus,
                );
                toggle_row(panel, "Туман:", &font, SetBtn::FogOn);
                value_row(
                    panel,
                    "Дальность тумана:",
                    &font,
                    SetBtn::FogMinus,
                    SetBtn::FogPlus,
                );
                toggle_row(panel, "VSync:", &font, SetBtn::Vsync);
                toggle_row(panel, "Полный экран:", &font, SetBtn::Fullscreen);

                panel.spawn(Node {
                    height: Val::Px(6.0),
                    ..default()
                });
                toggle_row(panel, "", &font, SetBtn::Close);
            });
        });
}

// ==================== ПРИМЕНЕНИЕ ====================

fn apply_graphics(
    mut commands: Commands,
    settings: Res<GraphicsSettings>,
    mut applied: Local<Option<AppliedSnap>>,
    mut shadow_res: ResMut<DirectionalLightShadowMap>,
    mut cam_q: Query<(Entity, &mut Projection), With<MainCamera>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut fog_far: Option<ResMut<FogFar>>,
    mut fog_enabled: Option<ResMut<FogEnabled>>,
) {
    let snap = AppliedSnap {
        bloom: settings.bloom,
        ssao: settings.ssao,
        vfog: settings.volumetric_fog,
        shadows: settings.shadows,
        fov: settings.fov_deg,
        fog: settings.fog,
        fog_far: settings.fog_far,
        vsync: settings.vsync,
        fullscreen: settings.fullscreen,
    };
    if let Some(prev) = applied.as_ref() {
        if *prev == snap {
            return;
        }
    }
    *applied = Some(snap);

    match fog_far.as_mut() {
        Some(f) => {
            f.0 = settings.fog_far;
        }
        None => {
            commands.insert_resource(FogFar(settings.fog_far));
        }
    }
    match fog_enabled.as_mut() {
        Some(e) => {
            e.0 = settings.fog;
        }
        None => {
            commands.insert_resource(FogEnabled(settings.fog));
        }
    }

    shadow_res.size = settings.shadows.map_size();

    if let Ok((cam_e, mut proj)) = cam_q.single_mut() {
        // --- Bloom ---
        if settings.bloom {
            commands.entity(cam_e).insert(Bloom {
                intensity: postfx::BLOOM_INTENSITY,
                low_frequency_boost: postfx::BLOOM_LOW_FREQ_BOOST,
                low_frequency_boost_curvature: postfx::BLOOM_LOW_FREQ_CURVATURE,
                high_pass_frequency: postfx::BLOOM_HIGH_PASS,
                composite_mode: BloomCompositeMode::EnergyConserving,
                ..default()
            });
        } else {
            commands.entity(cam_e).remove::<Bloom>();
        }

        // --- SSAO ---
        if settings.ssao {
            commands.entity(cam_e).insert(ScreenSpaceAmbientOcclusion {
                quality_level: match postfx::SSAO_QUALITY {
                    0 => ScreenSpaceAmbientOcclusionQualityLevel::Low,
                    1 => ScreenSpaceAmbientOcclusionQualityLevel::Medium,
                    2 => ScreenSpaceAmbientOcclusionQualityLevel::High,
                    _ => ScreenSpaceAmbientOcclusionQualityLevel::Ultra,
                },
                ..default()
            });
        } else {
            commands
                .entity(cam_e)
                .remove::<ScreenSpaceAmbientOcclusion>();
        }

        // --- VolumetricFog ---
        if settings.volumetric_fog {
            commands.entity(cam_e).insert(bevy::light::VolumetricFog {
                ambient_color: Color::srgba(0.55, 0.65, 0.85, 1.0),
                ambient_intensity: postfx::VFOG_AMBIENT_INTENSITY,
                jitter: postfx::VFOG_JITTER,
                step_count: postfx::VFOG_STEP_COUNT,
                ..default()
            });
        } else {
            commands
                .entity(cam_e)
                .remove::<bevy::light::VolumetricFog>();
        }

        // --- FOV ---
        if let Projection::Perspective(ref mut p) = *proj {
            p.fov = settings.fov_deg.to_radians();
            // Near/far держим согласованными с camera.rs, чтобы
            // смена настроек не рассинхронила depth precision.
            p.near = NEAR_CLIP;
            p.far = FAR_CLIP;
        }
    }

    if let Ok(mut win) = windows.single_mut() {
        win.present_mode = if settings.vsync {
            PresentMode::Fifo
        } else {
            PresentMode::Immediate
        };
        win.mode = if settings.fullscreen {
            WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current)
        } else {
            WindowMode::Windowed
        };
    }

    info!(
        target: "ip::settings",
        "Графика: пресет={} bloom={} ssao={} vfog={} shadows={:?} fov={:.0}° fog={} far={:.0}м vsync={} fullscreen={}",
        settings.preset_label(),
        settings.bloom, settings.ssao, settings.volumetric_fog,
        settings.shadows, settings.fov_deg,
        settings.fog, settings.fog_far,
        settings.vsync, settings.fullscreen,
    );
}

// ==================== ВЗАИМОДЕЙСТВИЕ ====================

fn settings_interaction(
    mut q: Query<
        (&SetBtn, &mut BackgroundColor, Has<Pressed>, Has<Hovered>),
        (Changed<Pressed>, With<Button>),
    >,
    mut settings: ResMut<GraphicsSettings>,
    mut settings_open: ResMut<SettingsUiOpen>,
    state: Res<State<GameState>>,
    mut vis_q: Query<&mut Visibility, With<SettingsRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    for (btn, mut color, pressed, hovered) in &mut q {
        if pressed {
            *color = BackgroundColor(COL_PRESSED);
            match btn {
                SetBtn::Preset => settings.cycle_preset(),
                SetBtn::Bloom => settings.bloom = !settings.bloom,
                SetBtn::Ssao => settings.ssao = !settings.ssao,
                SetBtn::VolFog => settings.volumetric_fog = !settings.volumetric_fog,
                SetBtn::Shadows => settings.shadows = settings.shadows.next(),
                SetBtn::FovMinus => settings.fov_deg = (settings.fov_deg - 2.0).max(50.0),
                SetBtn::FovPlus => settings.fov_deg = (settings.fov_deg + 2.0).min(110.0),
                SetBtn::FogOn => settings.fog = !settings.fog,
                SetBtn::FogMinus => settings.fog_far = (settings.fog_far - 50.0).max(150.0),
                SetBtn::FogPlus => settings.fog_far = (settings.fog_far + 50.0).min(2000.0),
                SetBtn::Vsync => settings.vsync = !settings.vsync,
                SetBtn::Fullscreen => settings.fullscreen = !settings.fullscreen,
                SetBtn::Close => {
                    settings_open.0 = false;
                    if let Ok(mut vis) = vis_q.single_mut() {
                        *vis = Visibility::Hidden;
                    }
                    if *state.get() == GameState::Playing {
                        if let Ok(mut cur) = cursor.single_mut() {
                            cur.grab_mode = CursorGrabMode::Locked;
                            cur.visible = false;
                        }
                    }
                }
            }
        } else if hovered {
            *color = BackgroundColor(COL_HOVER);
        } else {
            *color = BackgroundColor(COL_IDLE);
        }
    }
}

fn toggle_settings(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut q: Query<&mut Visibility, With<SettingsRoot>>,
    mut settings_open: ResMut<SettingsUiOpen>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::F2) {
        return;
    }
    if !matches!(*state.get(), GameState::Playing | GameState::Paused) {
        return;
    }

    settings_open.0 = !settings_open.0;

    info!(
        target: "ip::settings",
        "Оверлей настроек: {}",
        if settings_open.0 { "ОТКРЫТ" } else { "ЗАКРЫТ" },
    );

    let Ok(mut vis) = q.single_mut() else { return };
    *vis = if settings_open.0 {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };

    if let Ok(mut cur) = cursor.single_mut() {
        if settings_open.0 {
            cur.grab_mode = CursorGrabMode::None;
            cur.visible = true;
        } else if *state.get() == GameState::Playing {
            cur.grab_mode = CursorGrabMode::Locked;
            cur.visible = false;
        }
    }
}

fn update_labels(settings: Res<GraphicsSettings>, mut q: Query<(&SetLabel, &mut Text)>) {
    for (label, mut text) in &mut q {
        **text = match label.0 {
            SetBtn::Preset => settings.preset_label().to_string(),
            SetBtn::Bloom => on_off(settings.bloom),
            SetBtn::Ssao => on_off(settings.ssao),
            SetBtn::VolFog => on_off(settings.volumetric_fog),
            SetBtn::Shadows => settings.shadows.label().into(),
            SetBtn::FovMinus | SetBtn::FovPlus => format!("{:.0}°", settings.fov_deg),
            SetBtn::FogOn => on_off(settings.fog),
            SetBtn::FogMinus | SetBtn::FogPlus => format!("{:.0} м", settings.fog_far),
            SetBtn::Vsync => on_off(settings.vsync),
            SetBtn::Fullscreen => on_off(settings.fullscreen),
            SetBtn::Close => "Закрыть".into(),
        };
    }
}

fn on_off(v: bool) -> String {
    if v {
        "Вкл".into()
    } else {
        "Выкл".into()
    }
}

fn close_settings_overlay(
    mut settings_open: ResMut<SettingsUiOpen>,
    mut q: Query<&mut Visibility, With<SettingsRoot>>,
) {
    if settings_open.0 {
        debug!(target: "ip::settings", "Оверлей настроек принудительно закрыт");
    }
    settings_open.0 = false;
    if let Ok(mut vis) = q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

fn log_defaults(settings: Res<GraphicsSettings>) {
    info!(
        target: "ip::settings",
        "Настройки по умолчанию: пресет={} bloom={} ssao={} vfog={} shadows={:?} fov={:.0}° fog={} far={:.0}м vsync={} fullscreen={}",
        settings.preset_label(),
        settings.bloom, settings.ssao, settings.volumetric_fog,
        settings.shadows, settings.fov_deg,
        settings.fog, settings.fog_far,
        settings.vsync, settings.fullscreen,
    );
}

// ==================== ПЛАГИН ====================

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GraphicsSettings>()
            .init_resource::<SettingsUiOpen>()
            .insert_resource(FogFar(550.0))
            .insert_resource(FogEnabled(true))
            .add_systems(Startup, (setup_settings_ui, log_defaults))
            .add_systems(PostStartup, apply_graphics)
            .add_systems(OnEnter(GameState::MainMenu), close_settings_overlay)
            .add_systems(OnEnter(GameState::Paused), close_settings_overlay)
            .add_systems(
                Update,
                (
                    apply_graphics,
                    toggle_settings,
                    settings_interaction,
                    update_labels,
                ),
            );
    }
}
