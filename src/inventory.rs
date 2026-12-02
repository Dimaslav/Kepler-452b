//! Инвентарь игрока: сбор, подсчёт ресурсов и оверлей по клавише I.
//!
//! NEW (крафт): ItemKind расширен рецептными предметами; добавлен
//! `clear()` для загрузки сохранений.
//! NEW (save): Serialize/Deserialize на ItemKind.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::text::FontSource;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use serde::{Deserialize, Serialize};

use crate::player::Player;
use crate::state::GameState;

// ==================== ПРЕДМЕТЫ ====================

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ItemKind {
    // Базовые (собираются в мире)
    Log,
    Stone,
    Grass,
    Branch,
    // Крафт
    Plank,
    Rope,
    Torch,
    Campfire,
    Axe,
    Pickaxe,
    Knife,
}

impl ItemKind {
    pub fn name(&self) -> &'static str {
        match self {
            ItemKind::Log => "Бревно",
            ItemKind::Stone => "Камень",
            ItemKind::Grass => "Трава",
            ItemKind::Branch => "Ветка",
            ItemKind::Plank => "Доска",
            ItemKind::Rope => "Верёвка",
            ItemKind::Torch => "Факел",
            ItemKind::Campfire => "Костёр",
            ItemKind::Axe => "Топор",
            ItemKind::Pickaxe => "Кирка",
            ItemKind::Knife => "Нож",
        }
    }

    /// Короткое имя для компактного HUD-текста.
    pub fn short(&self) -> &'static str {
        match self {
            ItemKind::Log => "Брёвна",
            ItemKind::Stone => "Камни",
            ItemKind::Grass => "Трава",
            ItemKind::Branch => "Ветки",
            ItemKind::Plank => "Доски",
            ItemKind::Rope => "Верёвки",
            ItemKind::Torch => "Факелы",
            ItemKind::Campfire => "Костры",
            ItemKind::Axe => "Топоры",
            ItemKind::Pickaxe => "Кирки",
            ItemKind::Knife => "Ножи",
        }
    }

    /// Все виды — для окна инвентаря и сохранений.
    pub fn all() -> &'static [ItemKind] {
        &[
            ItemKind::Log,
            ItemKind::Stone,
            ItemKind::Grass,
            ItemKind::Branch,
            ItemKind::Plank,
            ItemKind::Rope,
            ItemKind::Torch,
            ItemKind::Campfire,
            ItemKind::Axe,
            ItemKind::Pickaxe,
            ItemKind::Knife,
        ]
    }

    /// Только базовые — для компактного HUD.
    pub fn base_all() -> &'static [ItemKind] {
        &[
            ItemKind::Log,
            ItemKind::Stone,
            ItemKind::Grass,
            ItemKind::Branch,
        ]
    }
}

// ==================== ИНВЕНТАРЬ ====================

#[derive(Resource, Default)]
pub struct Inventory {
    counts: HashMap<ItemKind, u32>,
}

impl Inventory {
    pub fn add(&mut self, kind: ItemKind, amount: u32) {
        *self.counts.entry(kind).or_insert(0) += amount;
    }

    pub fn get(&self, kind: ItemKind) -> u32 {
        *self.counts.get(&kind).unwrap_or(&0)
    }

    pub fn has_all(&self, cost: &[(ItemKind, u32)]) -> bool {
        cost.iter().all(|&(k, n)| self.get(k) >= n)
    }

    pub fn try_consume(&mut self, cost: &[(ItemKind, u32)]) -> bool {
        if !self.has_all(cost) {
            return false;
        }
        for &(k, n) in cost {
            if let Some(c) = self.counts.get_mut(&k) {
                *c = c.saturating_sub(n);
            }
        }
        true
    }

    pub fn total(&self) -> u32 {
        self.counts.values().sum()
    }

    /// Полный сброс — для загрузки сохранений.
    pub fn clear(&mut self) {
        self.counts.clear();
    }
}

// ==================== ПРЕДМЕТ В МИРЕ ====================

#[derive(Component)]
pub struct WorldItem {
    pub kind: ItemKind,
    pub amount: u32,
    pub pickup_radius: f32,
    pub spawn_delay: f32,
}

fn pickup_system(
    time: Res<Time>,
    mut commands: Commands,
    mut inv: ResMut<Inventory>,
    player_q: Query<&Transform, With<Player>>,
    mut items_q: Query<(Entity, &Transform, &mut WorldItem)>,
    mut sfx: MessageWriter<crate::audio::PlaySfx>,
) {
    let Ok(pt) = player_q.single() else { return };
    let dt = time.delta_secs();
    let px = pt.translation.x;
    let pz = pt.translation.z;

    for (e, it_tr, mut item) in items_q.iter_mut() {
        if item.spawn_delay > 0.0 {
            item.spawn_delay = (item.spawn_delay - dt).max(0.0);
            continue;
        }
        let dx = it_tr.translation.x - px;
        let dz = it_tr.translation.z - pz;
        let r = item.pickup_radius;
        if dx * dx + dz * dz <= r * r {
            inv.add(item.kind, item.amount);
            sfx.write(crate::audio::PlaySfx(crate::audio::SfxKind::Pickup));
            debug!(
                target: "ip::inv",
                "+{} {} (всего: {})",
                item.amount,
                item.kind.name(),
                inv.get(item.kind),
            );
            let _ = commands.entity(e).try_despawn();
        }
    }
}

fn clear_items_on_menu(mut commands: Commands, q: Query<Entity, With<WorldItem>>) {
    for e in &q {
        let _ = commands.entity(e).try_despawn();
    }
}

// ==================== ОВЕРЛЕЙ ИНВЕНТАРЯ ====================

#[derive(Resource, Clone, Copy, Default, PartialEq, Eq)]
pub struct InventoryUiOpen(pub bool);

#[derive(Component)]
struct InventoryRoot;

#[derive(Component)]
struct InvRowText(ItemKind);

#[derive(Component)]
struct InvTotalText;

const GLASS: Color = Color::srgba(0.05, 0.07, 0.10, 0.92);
const GLASS_BORDER: Color = Color::srgba(1.0, 0.75, 0.35, 0.55);
const AMBER: Color = Color::srgb(1.0, 0.78, 0.35);
const AMBER_DIM: Color = Color::srgba(1.0, 0.78, 0.35, 0.6);
const TEXT_MAIN: Color = Color::srgb(0.92, 0.95, 1.0);
const TEXT_DIM: Color = Color::srgba(0.75, 0.82, 0.92, 0.85);

fn setup_inventory_ui(mut commands: Commands, server: Res<AssetServer>) {
    let font = server.load("fonts/font.ttf");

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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            Visibility::Hidden,
            InventoryRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    padding: UiRect::all(Val::Px(22.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    min_width: Val::Px(420.0),
                    max_height: Val::Px(620.0),
                    ..default()
                },
                BackgroundColor(GLASS),
                BorderColor::all(GLASS_BORDER),
            ))
            .with_children(|panel| {
                panel.spawn((
                    Text::new("◤  ИНВЕНТАРЬ"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(AMBER),
                ));
                panel.spawn((
                    Text::new("Нажми I, чтобы закрыть"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(AMBER_DIM),
                ));
                panel.spawn(Node {
                    height: Val::Px(6.0),
                    ..default()
                });

                for kind in ItemKind::all() {
                    panel
                        .spawn((
                            Node {
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(12.0),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                padding: UiRect::new(
                                    Val::Px(8.0),
                                    Val::Px(8.0),
                                    Val::Px(6.0),
                                    Val::Px(6.0),
                                ),
                                border: UiRect::all(Val::Px(1.0)),
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.25)),
                            BorderColor::all(Color::srgba(1.0, 0.75, 0.35, 0.25)),
                        ))
                        .with_children(|row| {
                            row.spawn((
                                Text::new(kind.name()),
                                TextFont {
                                    font: FontSource::Handle(font.clone()),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(TEXT_MAIN),
                            ));
                            row.spawn((
                                Text::new("0"),
                                TextFont {
                                    font: FontSource::Handle(font.clone()),
                                    font_size: FontSize::Px(16.0),
                                    ..default()
                                },
                                TextColor(AMBER),
                                InvRowText(*kind),
                            ));
                        });
                }

                panel.spawn(Node {
                    height: Val::Px(4.0),
                    ..default()
                });
                panel.spawn((
                    Text::new("Всего предметов: 0"),
                    TextFont {
                        font: FontSource::Handle(font.clone()),
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(TEXT_DIM),
                    InvTotalText,
                ));
            });
        });
}

fn toggle_inventory(
    keys: Res<ButtonInput<KeyCode>>,
    state: Res<State<GameState>>,
    mut open: ResMut<InventoryUiOpen>,
    mut q: Query<&mut Visibility, With<InventoryRoot>>,
    mut cursor: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if !keys.just_pressed(KeyCode::KeyI) {
        return;
    }
    if *state.get() != GameState::Playing {
        return;
    }

    open.0 = !open.0;
    info!(
        target: "ip::inv",
        "Оверлей инвентаря: {}",
        if open.0 { "ОТКРЫТ" } else { "ЗАКРЫТ" },
    );

    if let Ok(mut vis) = q.single_mut() {
        *vis = if open.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut cur) = cursor.single_mut() {
        if open.0 {
            cur.grab_mode = CursorGrabMode::None;
            cur.visible = true;
        } else {
            cur.grab_mode = CursorGrabMode::Locked;
            cur.visible = false;
        }
    }
}

fn update_inventory_ui(
    inv: Res<Inventory>,
    mut rows: Query<(&InvRowText, &mut Text), Without<InvTotalText>>,
    mut total: Query<&mut Text, With<InvTotalText>>,
) {
    if !inv.is_changed() {
        return;
    }
    for (row, mut t) in &mut rows {
        **t = format!("{}", inv.get(row.0));
    }
    if let Ok(mut t) = total.single_mut() {
        **t = format!("Всего предметов: {}", inv.total());
    }
}

fn force_close_inventory(
    mut open: ResMut<InventoryUiOpen>,
    mut q: Query<&mut Visibility, With<InventoryRoot>>,
) {
    open.0 = false;
    if let Ok(mut vis) = q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

// ==================== ПЛАГИН ====================

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Inventory>()
            .init_resource::<InventoryUiOpen>()
            .add_systems(Startup, setup_inventory_ui)
            .add_systems(
                Update,
                (
                    pickup_system.run_if(in_state(GameState::Playing)),
                    toggle_inventory.run_if(in_state(GameState::Playing)),
                    update_inventory_ui,
                ),
            )
            .add_systems(OnEnter(GameState::MainMenu), clear_items_on_menu)
            .add_systems(OnEnter(GameState::MainMenu), force_close_inventory)
            .add_systems(OnEnter(GameState::Paused), force_close_inventory);
    }
}
