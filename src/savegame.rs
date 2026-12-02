//! Сохранение / загрузка мира Kepler-442b.
//!
//! FIX (seed restore): `request_load` теперь пишет seed в
//! `world::WorldLoadRequest`, а не просто игнорирует его.
//! `world::on_enter_playing` регенерирует мир с этим seed'ом.
//!
//! FIX (autosave): `AutoSaveTimer` стартует со 120.0, а не с 0.0,
//! иначе первый автосейв срабатывает на первом кадре Playing.

use std::fs;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::building::{Building, BuildingAssets, BuildingKind};
use crate::day_night::DayNightCycle;
use crate::discovery::DiscoveryMap;
use crate::inventory::{Inventory, ItemKind};
use crate::player::{Player, SpeedMode};
use crate::state::GameState;
use crate::weather::{Season, Weather, WeatherKind};
use crate::world::{WorldLoadRequest, WorldSeed};

const SAVE_PATH: &str = "savegame.ron";
const SAVE_VERSION: u32 = 1;

// ==================== ФОРМАТ ====================

#[derive(Serialize, Deserialize, Debug)]
pub struct SaveGame {
    pub version: u32,
    pub seed: u64,
    pub player: PlayerSave,
    pub inventory: Vec<(ItemKind, u32)>,
    pub buildings: Vec<BuildingSave>,
    pub discovery_cells: Vec<[i32; 2]>,
    pub day_time: f32,
    pub weather_kind: String,
    pub weather_intensity: f32,
    pub weather_time_left: f32,
    pub season: String,
    pub season_time: f32,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct PlayerSave {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub first_person: bool,
    pub health: f32,
    pub stamina: f32,
    pub speed_mode: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct BuildingSave {
    pub kind: String,
    pub pos: [f32; 3],
    pub yaw: f32,
}

#[derive(Resource, Default)]
pub struct PendingLoad(pub Option<SaveGame>);

#[derive(Resource)]
pub struct AutoSaveTimer(pub f32);

impl Default for AutoSaveTimer {
    fn default() -> Self {
        // FIX: старт со 120 секунд, иначе первый тик сразу сохраняет.
        Self(120.0)
    }
}

// ==================== SERIALIZE HELPERS ====================

fn speed_mode_str(m: SpeedMode) -> String {
    match m {
        SpeedMode::Walk => "Walk".into(),
        SpeedMode::Run => "Run".into(),
        SpeedMode::Sprint => "Sprint".into(),
        SpeedMode::God => "God".into(),
    }
}

fn str_speed_mode(s: &str) -> SpeedMode {
    match s {
        "Walk" => SpeedMode::Walk,
        "Run" => SpeedMode::Run,
        "Sprint" => SpeedMode::Sprint,
        "God" => SpeedMode::God,
        _ => SpeedMode::Walk,
    }
}

fn building_kind_str(k: BuildingKind) -> String {
    match k {
        BuildingKind::Simple => "Simple".into(),
        BuildingKind::Medium => "Medium".into(),
        BuildingKind::Insulated => "Insulated".into(),
        BuildingKind::Excellent => "Excellent".into(),
        BuildingKind::Wall => "Wall".into(),
        BuildingKind::Floor => "Floor".into(),
        BuildingKind::Roof => "Roof".into(),
        BuildingKind::Door => "Door".into(),
        BuildingKind::Fence => "Fence".into(),
        BuildingKind::Workbench => "Workbench".into(),
        BuildingKind::Chest => "Chest".into(),
        BuildingKind::Bed => "Bed".into(),
    }
}

fn str_building_kind(s: &str) -> Option<BuildingKind> {
    Some(match s {
        "Simple" => BuildingKind::Simple,
        "Medium" => BuildingKind::Medium,
        "Insulated" => BuildingKind::Insulated,
        "Excellent" => BuildingKind::Excellent,
        "Wall" => BuildingKind::Wall,
        "Floor" => BuildingKind::Floor,
        "Roof" => BuildingKind::Roof,
        "Door" => BuildingKind::Door,
        "Fence" => BuildingKind::Fence,
        "Workbench" => BuildingKind::Workbench,
        "Chest" => BuildingKind::Chest,
        "Bed" => BuildingKind::Bed,
        _ => return None,
    })
}

fn weather_kind_str(k: WeatherKind) -> String {
    format!("{:?}", k)
}

fn str_weather_kind(s: &str) -> WeatherKind {
    match s {
        "Clear" => WeatherKind::Clear,
        "Cloudy" => WeatherKind::Cloudy,
        "Rain" => WeatherKind::Rain,
        "Storm" => WeatherKind::Storm,
        "Snow" => WeatherKind::Snow,
        "Fog" => WeatherKind::Fog,
        _ => WeatherKind::Clear,
    }
}

fn season_str(s: Season) -> String {
    format!("{:?}", s)
}

fn str_season(s: &str) -> Season {
    match s {
        "Spring" => Season::Spring,
        "Summer" => Season::Summer,
        "Autumn" => Season::Autumn,
        "Winter" => Season::Winter,
        _ => Season::Summer,
    }
}

// ==================== SAVE ====================

#[allow(clippy::too_many_arguments)]
pub fn save_game(
    seed: Option<Res<WorldSeed>>,
    player_q: Query<(&Transform, &Player)>,
    inv: Res<Inventory>,
    buildings_q: Query<(&Transform, &Building)>,
    discovery: Res<DiscoveryMap>,
    cycle: Res<DayNightCycle>,
    weather: Res<Weather>,
) {
    let Some(seed) = seed else {
        warn!(target: "ip::save", "Нет WorldSeed — сохранить невозможно");
        return;
    };
    let Ok((pt, player)) = player_q.single() else {
        warn!(target: "ip::save", "Нет игрока — сохранить невозможно");
        return;
    };

    let save = SaveGame {
        version: SAVE_VERSION,
        seed: seed.0,
        player: PlayerSave {
            pos: [pt.translation.x, pt.translation.y, pt.translation.z],
            yaw: player.yaw,
            pitch: player.pitch,
            first_person: player.first_person,
            health: player.health_public(),
            stamina: player.stamina_public(),
            speed_mode: speed_mode_str(player.speed_mode),
        },
        inventory: ItemKind::all().iter().map(|&k| (k, inv.get(k))).collect(),
        buildings: buildings_q
            .iter()
            .map(|(t, b)| BuildingSave {
                kind: building_kind_str(b.kind),
                pos: [t.translation.x, t.translation.y, t.translation.z],
                yaw: t.rotation.to_euler(EulerRot::YXZ).0,
            })
            .collect(),
        discovery_cells: discovery.dump_cells(),
        day_time: cycle.time,
        weather_kind: weather_kind_str(weather.kind),
        weather_intensity: weather.intensity,
        weather_time_left: weather.time_left,
        season: season_str(weather.season),
        season_time: weather.season_time,
    };

    match ron::ser::to_string_pretty(&save, ron::ser::PrettyConfig::default()) {
        Ok(text) => match fs::write(SAVE_PATH, text) {
            Ok(()) => info!(
                target: "ip::save",
                "Мир сохранён: {} ({} построек, {} клеток, seed=0x{:016X})",
                SAVE_PATH,
                save.buildings.len(),
                save.discovery_cells.len(),
                save.seed,
            ),
            Err(e) => warn!(target: "ip::save", "Ошибка записи: {}", e),
        },
        Err(e) => warn!(target: "ip::save", "Ошибка сериализации: {}", e),
    }
}

// ==================== LOAD ====================

/// FIX (seed restore): пишем seed в WorldLoadRequest, чтобы
/// `world::on_enter_playing` регенерировал мир с ним.
pub fn request_load(
    mut commands: Commands,
    mut next_state: ResMut<NextState<GameState>>,
    current: Res<State<GameState>>,
) {
    let text = match fs::read_to_string(SAVE_PATH) {
        Ok(t) => t,
        Err(_) => {
            warn!(target: "ip::save", "Файл сохранения не найден");
            return;
        }
    };
    let save: SaveGame = match ron::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            warn!(target: "ip::save", "Ошибка парсинга: {}", e);
            return;
        }
    };
    if save.version != SAVE_VERSION {
        warn!(
            target: "ip::save",
            "Версия сохранения {} != {}",
            save.version, SAVE_VERSION,
        );
        return;
    }

    info!(
        target: "ip::save",
        "Запрос загрузки: seed=0x{:016X}, {} построек, {} клеток",
        save.seed,
        save.buildings.len(),
        save.discovery_cells.len(),
    );

    // КЛЮЧЕВОЕ: сообщаем миру, с каким seed'ом его надо построить.
    commands.insert_resource(WorldLoadRequest(Some(save.seed)));

    commands.insert_resource(PendingLoad(Some(save)));

    // Перезапускаем мир: MainMenu → Playing. Если уже в Playing —
    // надо перейти в MainMenu, чтобы OnEnter(Playing) сработал заново.
    if *current.get() == GameState::Playing {
        next_state.set(GameState::MainMenu);
    } else {
        next_state.set(GameState::Playing);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_pending_load(
    mut pending: ResMut<PendingLoad>,
    mut player_q: Query<(&mut Transform, &mut Player)>,
    mut inv: ResMut<Inventory>,
    mut discovery: ResMut<DiscoveryMap>,
    mut cycle: ResMut<DayNightCycle>,
    mut weather: ResMut<Weather>,
    mut commands: Commands,
    assets: Option<Res<BuildingAssets>>,
    buildings_q: Query<Entity, With<Building>>,
) {
    let Some(save) = pending.0.take() else { return };

    // 1) Удаляем существующие постройки (важно при загрузке поверх старого мира).
    for e in &buildings_q {
        let _ = commands.entity(e).try_despawn();
    }

    // 2) Игрок.
    if let Ok((mut pt, mut p)) = player_q.single_mut() {
        pt.translation = Vec3::from(save.player.pos);
        p.yaw = save.player.yaw;
        p.pitch = save.player.pitch;
        p.first_person = save.player.first_person;
        p.set_speed_mode(str_speed_mode(&save.player.speed_mode));
        p.set_health(save.player.health);
        p.set_stamina(save.player.stamina);
    }

    // 3) Инвентарь.
    inv.clear();
    for (k, n) in &save.inventory {
        if *n > 0 {
            inv.add(*k, *n);
        }
    }

    // 4) Discovery.
    discovery.restore_cells(&save.discovery_cells);

    // 5) Время суток.
    cycle.time = save.day_time;

    // 6) Погода.
    weather.kind = str_weather_kind(&save.weather_kind);
    weather.intensity = save.weather_intensity;
    weather.time_left = save.weather_time_left;
    weather.season = str_season(&save.season);
    weather.season_time = save.season_time;

    // 7) Постройки.
    if let Some(assets) = assets {
        for b in &save.buildings {
            let Some(kind) = str_building_kind(&b.kind) else {
                continue;
            };
            let pos = Vec3::from(b.pos);
            crate::building::spawn_building(&mut commands, &assets, kind, pos, b.yaw);
        }
    }

    info!(
        target: "ip::save",
        "Мир загружен: seed=0x{:016X}, {} построек, {} клеток, погода {:?}",
        save.seed,
        save.buildings.len(),
        save.discovery_cells.len(),
        weather.kind,
    );
}

// ==================== АВТОСЕЙВ ====================

#[allow(clippy::too_many_arguments)]
fn autosave_tick(
    time: Res<Time>,
    mut timer: ResMut<AutoSaveTimer>,
    seed: Option<Res<WorldSeed>>,
    player_q: Query<(&Transform, &Player)>,
    inv: Res<Inventory>,
    buildings_q: Query<(&Transform, &Building)>,
    discovery: Res<DiscoveryMap>,
    cycle: Res<DayNightCycle>,
    weather: Res<Weather>,
) {
    timer.0 -= time.delta_secs();
    if timer.0 > 0.0 {
        return;
    }
    timer.0 = 120.0;
    save_game(seed, player_q, inv, buildings_q, discovery, cycle, weather);
    info!(target: "ip::save", "Автосохранение выполнено");
}

// ==================== ХОТКЕИ ====================

#[allow(clippy::too_many_arguments)]
fn save_load_hotkeys(
    keys: Res<ButtonInput<KeyCode>>,
    seed: Option<Res<WorldSeed>>,
    player_q: Query<(&Transform, &Player)>,
    inv: Res<Inventory>,
    buildings_q: Query<(&Transform, &Building)>,
    discovery: Res<DiscoveryMap>,
    cycle: Res<DayNightCycle>,
    weather: Res<Weather>,
    commands: Commands,
    next_state: ResMut<NextState<GameState>>,
    current: Res<State<GameState>>,
) {
    if keys.just_pressed(KeyCode::F5) {
        save_game(seed, player_q, inv, buildings_q, discovery, cycle, weather);
    }
    // F9 — load. (Debug-хоткей SSAO перенесён на F13 в scene.rs.)
    if keys.just_pressed(KeyCode::F9) {
        request_load(commands, next_state, current);
    }
}

// ==================== UI-КНОПКИ ====================

#[derive(Message, Clone, Copy)]
pub struct SaveRequest;

#[derive(Message, Clone, Copy)]
pub struct LoadRequest;

fn handle_save_request(
    mut req: MessageReader<SaveRequest>,
    seed: Option<Res<WorldSeed>>,
    player_q: Query<(&Transform, &Player)>,
    inv: Res<Inventory>,
    buildings_q: Query<(&Transform, &Building)>,
    discovery: Res<DiscoveryMap>,
    cycle: Res<DayNightCycle>,
    weather: Res<Weather>,
) {
    if req.read().next().is_none() {
        return;
    }
    save_game(seed, player_q, inv, buildings_q, discovery, cycle, weather);
}

fn handle_load_request(
    mut req: MessageReader<LoadRequest>,
    commands: Commands,
    next_state: ResMut<NextState<GameState>>,
    current: Res<State<GameState>>,
) {
    if req.read().next().is_none() {
        return;
    }
    request_load(commands, next_state, current);
}

// ==================== ПЛАГИН ====================

pub struct SavePlugin;

impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingLoad>()
            .init_resource::<AutoSaveTimer>()
            .add_message::<SaveRequest>()
            .add_message::<LoadRequest>()
            .add_systems(
                Update,
                (save_load_hotkeys, autosave_tick).run_if(in_state(GameState::Playing)),
            )
            .add_systems(Update, (handle_save_request, handle_load_request))
            .add_systems(
                OnEnter(GameState::Playing),
                apply_pending_load.after(crate::player::spawn_player),
            );
    }
}
