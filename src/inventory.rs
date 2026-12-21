//! Client-only Skysoft protection and O-drag bindings; no background item actions.
use crate::{
    bindings::{self, Addition, Pair},
    protection,
};
use mod_api::{ClientHost, DrawContext, MenuClick, MenuRef, MenuSlotKind, Text};
use serde_json::{Value, json};
use std::collections::HashSet;

const FILE: &str = "skyblock_core/skysoft_protection.json";
const BINDINGS_FILE: &str = "skyblock_core/slot_bindings.json";

pub fn load_json(host: &dyn ClientHost, file: &str, resource: &str) -> Value {
    mod_api::ConfigPath::new(file)
        .ok()
        .and_then(|path| host.data_files().read(&path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .or_else(|| crate::read_json(host, resource, None))
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

fn save(host: &dyn ClientHost, file: &str, value: &Value) -> Result<(), String> {
    let path = mod_api::ConfigPath::new(file).map_err(|e| format!("{e:?}"))?;
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    host.data_files()
        .write(&path, &bytes)
        .map_err(|e| format!("{e:?}"))
}

#[derive(Default)]
pub struct Inventory {
    loaded: bool,
    document: Value,
    binding_document: Value,
    protected: HashSet<String>,
    pub pairs: Vec<Pair>,
    pub binding_down: bool,
    protect_down: bool,
    drag: Option<(u32, bool)>,
    menu: Option<MenuRef>,
    panel: [f32; 4],
    messages: Vec<String>,
    protection_cache: crate::inventory_perf::Slots<bool>,
    pub(super) hover_prices: crate::inventory_perf::HoverPrices,
}

#[derive(Clone, Copy)]
struct Slot {
    index: usize,
    player: u32,
    rect: [f32; 4],
    menu_item: bool,
}

fn slots(host: &dyn ClientHost, menu: MenuRef) -> Vec<Slot> {
    let kinds = menu.slot_kinds(host).unwrap_or_default();
    menu.slot_boxes(host)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter_map(|(index, rect)| {
            let MenuSlotKind::Player(player) = *kinds.get(index)? else {
                return None;
            };
            if player > 40 {
                return None;
            }
            let menu_item = player == 8
                && menu.slot(host, index).flatten().is_some_and(|s| {
                    protection::custom_string(&s, "id").as_deref() == Some("SKYBLOCK_MENU")
                });
            Some(Slot {
                index,
                player,
                rect: rect?,
                menu_item,
            })
        })
        .collect()
}

fn hovered(slots: &[Slot], mouse: [f32; 2]) -> Option<Slot> {
    slots.iter().copied().find(|s| {
        let [x, y, _, _] = s.rect;
        crate::leap::hit([x - 1.0, y - 1.0, 18.0, 18.0], mouse)
    })
}

fn notice(messages: &mut Vec<String>, message: &str) {
    messages.push(message.to_owned());
}

impl Inventory {
    pub fn flush_messages(&mut self, host: &mut dyn ClientHost) {
        for message in self.messages.drain(..) {
            let _ = host.chat_line(Text::literal(format!("§a[SkyblockCore] §f{message}")));
        }
    }
    pub fn set_panel(&mut self, panel: [f32; 4]) {
        self.panel = panel;
    }
    pub fn load(&mut self, host: &dyn ClientHost) {
        if self.loaded {
            return;
        }
        self.document = load_json(host, FILE, crate::PROTECTION_PATH);
        self.protected = self
            .document
            .get("protected_item_uuids")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(protection::normalize_uuid)
            .collect();
        self.binding_document = load_json(host, BINDINGS_FILE, "skyblock_core:slot_bindings.json");
        self.pairs = bindings::load(&self.binding_document);
        self.loaded = true;
    }

    pub fn reset_input(&mut self) {
        self.binding_down = false;
        self.protect_down = false;
        self.drag = None;
        self.menu = None;
        self.protection_cache.clear();
    }

    fn sync_menu(&mut self, menu: MenuRef) {
        if self.menu != Some(menu) {
            self.reset_input();
            self.menu = Some(menu);
        }
    }

    pub fn is_protected(&self, stack: &mod_api::ItemStack) -> bool {
        self.document
            .get("protect_items_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true)
            && protection::uuid(stack).is_some_and(|uuid| self.protected.contains(&uuid))
    }

    pub fn world_drop_blocked(&mut self, host: &dyn ClientHost, dungeon: bool) -> bool {
        self.load(host);
        if dungeon
            && !host.modifiers().control()
            && self
                .document
                .get("allow_dungeon_ultimates")
                .and_then(Value::as_bool)
                .unwrap_or(true)
        {
            return false;
        }
        host.local_held_stack(mod_api::Hand::Main)
            .is_some_and(|s| self.is_protected(&s))
    }

    pub fn publish_drop_guard(&mut self, host: &dyn ClientHost, enabled: bool, dungeon: bool) {
        self.load(host);
        let feature_enabled = self
            .document
            .get("protect_items_enabled")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let allow_ultimate = self
            .document
            .get("allow_dungeon_ultimates")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        protection::publish_drop_guard(
            host.local_player().and_then(|p| p.level(host)),
            enabled && feature_enabled,
            dungeon,
            allow_ultimate,
            &self.protected,
        );
    }

    pub fn key(
        &mut self,
        host: &dyn ClientHost,
        key: &str,
        pressed: bool,
        repeat: bool,
        protect_enabled: bool,
        bindings_enabled: bool,
    ) -> bool {
        let Some(menu) = host.screen_menu() else {
            self.reset_input();
            return false;
        };
        self.load(host);
        self.sync_menu(menu);
        if key == "key.keyboard.o" && bindings_enabled {
            if pressed {
                if !self.binding_down {
                    let hovered = hovered(&slots(host, menu), host.cursor());
                    self.drag = hovered
                        .filter(|s| !s.menu_item && s.player <= 39)
                        .map(|s| (s.player, self.pairs.iter().any(|p| p.contains(s.player))));
                }
                self.binding_down = true;
            } else {
                self.binding_down = false;
                let target = hovered(&slots(host, menu), host.cursor())
                    .filter(|s| !s.menu_item && s.player <= 39);
                if let Some((source, was_bound)) = self.drag.take() {
                    let before = self.pairs.clone();
                    bindings::release_drag(
                        &mut self.pairs,
                        source,
                        was_bound,
                        target.map(|s| s.player),
                    );
                    if before != self.pairs {
                        bindings::store(&mut self.binding_document, &self.pairs);
                        if let Err(error) = save(host, BINDINGS_FILE, &self.binding_document) {
                            self.pairs = before;
                            notice(
                                &mut self.messages,
                                &format!("Could not save slot bindings: {error}"),
                            );
                        }
                    }
                }
            }
            return true;
        }
        if key == "key.keyboard.l"
            && protect_enabled
            && self
                .document
                .get("protect_items_enabled")
                .and_then(Value::as_bool)
                .unwrap_or(true)
        {
            if !pressed {
                self.protect_down = false;
                return true;
            }
            if repeat || self.protect_down {
                return true;
            }
            self.protect_down = true;
            let Some(slot) = menu
                .hovered_slot(host)
                .and_then(|i| slots(host, menu).into_iter().find(|s| s.index == i))
            else {
                notice(
                    &mut self.messages,
                    "Hover an item in your inventory to protect it.",
                );
                return true;
            };
            let Some(stack) = menu.slot(host, slot.index).flatten() else {
                notice(&mut self.messages, "Hold or hover a SkyBlock item first.");
                return true;
            };
            let Some(uuid) = protection::uuid(&stack) else {
                notice(
                    &mut self.messages,
                    "That item does not have a SkyBlock UUID.",
                );
                return true;
            };
            self.protection_cache.clear();
            let added = !self.protected.remove(&uuid);
            if added {
                self.protected.insert(uuid.clone());
            }
            let mut uuids: Vec<_> = self.protected.iter().cloned().collect();
            uuids.sort();
            self.document["protected_item_uuids"] = json!(uuids);
            match save(host, FILE, &self.document) {
                Ok(()) => notice(
                    &mut self.messages,
                    if added {
                        "Item protected."
                    } else {
                        "Item unprotected."
                    },
                ),
                Err(error) => {
                    if added {
                        self.protected.remove(&uuid);
                    } else {
                        self.protected.insert(uuid);
                    }
                    notice(
                        &mut self.messages,
                        &format!("Could not save item protection: {error}"),
                    );
                }
            }
            return true;
        }
        false
    }

    pub fn block_drop_key(&mut self, host: &dyn ClientHost, menu: MenuRef) -> bool {
        self.load(host);
        menu.hovered_slot(host)
            .and_then(|i| menu.slot(host, i).flatten())
            .is_some_and(|s| self.is_protected(&s))
    }

    pub fn block_sale_key(&mut self, host: &dyn ClientHost, menu: MenuRef) -> bool {
        self.load(host);
        let Some(slot) = menu
            .hovered_slot(host)
            .and_then(|i| slots(host, menu).into_iter().find(|s| s.index == i))
        else {
            return false;
        };
        let Some(stack) = menu.slot(host, slot.index).flatten() else {
            return false;
        };
        let lore = stack
            .lore(host)
            .iter()
            .map(|t| t.plain())
            .collect::<Vec<_>>();
        let blocked = self.is_protected(&stack)
            && protection::is_sale(&host.screen_title().unwrap_or_default(), &lore);
        if blocked {
            notice(
                &mut self.messages,
                &format!(
                    "{} is protected.",
                    stack.display_name_plain(host).unwrap_or_default()
                ),
            );
        }
        blocked
    }

    pub fn mouse(
        &mut self,
        host: &mut dyn ClientHost,
        menu: MenuRef,
        input: &mod_api::ContainerMouseInput,
        modifiers: u32,
        protect_enabled: bool,
        bindings_enabled: bool,
    ) -> bool {
        self.load(host);
        self.sync_menu(menu);
        let mod_api::ContainerMouseInput::Button { button, pressed } = *input else {
            return bindings_enabled && self.binding_down;
        };
        if bindings_enabled && self.binding_down {
            return true;
        }
        if !pressed {
            return false;
        }
        let slots = slots(host, menu);
        let hovered = menu
            .hovered_slot(host)
            .and_then(|i| slots.iter().copied().find(|s| s.index == i));
        if protect_enabled {
            // Drops outside the panel use the carried stack; empty space inside does not.
            let outside = (0..=1).contains(&button)
                && self.panel[2] > 0.0
                && !crate::leap::hit(self.panel, host.cursor());
            let title = host.screen_title().unwrap_or_default();
            let sale = hovered.is_some_and(|s| {
                menu.slot(host, s.index).flatten().is_some_and(|stack| {
                    protection::is_sale(
                        &title,
                        &stack
                            .lore(host)
                            .iter()
                            .map(|t| t.plain())
                            .collect::<Vec<_>>(),
                    )
                })
            });
            let stack = if outside {
                menu.carried(host).flatten()
            } else if sale {
                hovered.and_then(|s| menu.slot(host, s.index).flatten())
            } else {
                None
            };
            if let Some(stack) = stack.filter(|s| self.is_protected(s)) {
                if sale {
                    notice(
                        &mut self.messages,
                        &format!(
                            "{} is protected.",
                            stack.display_name_plain(host).unwrap_or_default()
                        ),
                    );
                }
                return true;
            }
        }
        if bindings_enabled && modifiers & 1 != 0 && (0..=1).contains(&button) {
            let Some(slot) = hovered.filter(|s| !s.menu_item && s.player <= 39) else {
                return false;
            };
            bindings::repair(&mut self.pairs);
            let decision = bindings::shift_click(&self.pairs, slot.player);
            if decision == bindings::ShiftClick::Unbound {
                return false;
            }
            if let bindings::ShiftClick::Swap(Pair(a, b)) = decision {
                if let (Some(first), Some(second)) = (
                    slots.iter().find(|s| s.player == a && !s.menu_item),
                    slots.iter().find(|s| s.player == b && !s.menu_item),
                ) {
                    let (other, hotbar) = if b <= 8 { (first, b) } else { (second, a) };
                    let _ = menu.click(
                        host,
                        &[MenuClick::Swap {
                            slot: other.index,
                            with: mod_api::SwapWith::Hotbar(hotbar as u8),
                        }],
                    );
                }
            }
            return true;
        }
        false
    }

    pub fn render(
        &mut self,
        host: &dyn ClientHost,
        draw: &mut dyn DrawContext,
        protect_enabled: bool,
        bindings_enabled: bool,
    ) {
        let Some(menu) = host.screen_menu() else {
            self.reset_input();
            return;
        };
        self.load(host);
        self.sync_menu(menu);
        let _profile =
            crate::inventory_perf::Sample::start(crate::inventory_perf::Pass::Slots, true);
        if protect_enabled && !self.protected.is_empty() {
            let protected = &self.protected;
            let marking_enabled = self.document["protect_items_enabled"]
                .as_bool()
                .unwrap_or(true);
            let mut glyph_width = None;
            for (index, rect) in menu
                .slot_boxes(host)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
            {
                let Some(rect) = rect else {
                    continue;
                };
                if marking_enabled
                    && self.protection_cache.observe(
                        index,
                        menu.slot(host, index).flatten(),
                        |stack| {
                            protection::uuid(stack).is_some_and(|uuid| protected.contains(&uuid))
                        },
                    ) == Some(&true)
                {
                    let width = *glyph_width.get_or_insert_with(|| draw.text_width("✦"));
                    draw.text(
                        "✦",
                        [rect[0] + 16.0 - width, rect[1] + 7.0],
                        0xc5ffff82,
                        true,
                    );
                }
            }
        }
        if !bindings_enabled || (self.pairs.is_empty() && !self.binding_down) {
            return;
        }
        let slots = slots(host, menu);
        let hovered = hovered(&slots, host.cursor()).filter(|s| s.player <= 39);
        for &Pair(a, b) in &self.pairs {
            if let (Some(a), Some(b)) = (
                slots.iter().find(|s| s.player == a),
                slots.iter().find(|s| s.player == b),
            ) {
                highlight(draw, a.rect, 0xffff9396);
                highlight(draw, b.rect, 0xffff9396);
                line(draw, center(a.rect), center(b.rect), 0xccff9396);
                if host.modifiers().shift()
                    && hovered.is_some_and(|s| s.player == a.player || s.player == b.player)
                {
                    let partner = if hovered.is_some_and(|s| s.player == a.player) {
                        b
                    } else {
                        a
                    };
                    highlight(draw, partner.rect, 0xffffffff);
                    line(draw, center(a.rect), center(b.rect), 0xddffffff);
                }
            }
        }
        if self.binding_down {
            if let Some((source, _)) = self.drag {
                if let Some(source) = slots.iter().find(|s| s.player == source) {
                    highlight(draw, source.rect, 0xffff9396);
                    let mut tooltip = None;
                    let mut end = host.cursor();
                    if let Some(target) = hovered {
                        end = center(target.rect);
                        highlight(draw, target.rect, 0xffff9396);
                        tooltip = if target.menu_item {
                            Some(vec![
                                "§cInvalid Slot Binding",
                                "§7The §eSkyBlock Menu §7slot can't be bound.",
                                "§7Pick a different slot.",
                            ])
                        } else if target.player == source.player {
                            None
                        } else {
                            match bindings::addition(&self.pairs, source.player, target.player) {
                                Addition::Invalid => Some(vec![
                                    "§cInvalid Slot Binding",
                                    "§7Pick a §ehotbar slot§7.",
                                    "§7At least one side must be hotbar.",
                                ]),
                                Addition::Conflict => Some(vec![
                                    "§cInvalid Slot Binding",
                                    "§7One of these slots is already bound.",
                                    "§7Unbind it first.",
                                ]),
                                _ => None,
                            }
                        };
                    }
                    line(draw, center(source.rect), end, 0xccff9396);
                    if let Some(lines) = tooltip {
                        let lines = lines.iter().map(|s| Text::literal(*s)).collect::<Vec<_>>();
                        let _ = draw.gui_tooltip(&lines, host.cursor());
                    }
                }
            } else if let Some(slot) = hovered.filter(|s| !s.menu_item) {
                highlight(
                    draw,
                    slot.rect,
                    if self.pairs.iter().any(|p| p.contains(slot.player)) {
                        0xffffffff
                    } else {
                        0xffff9396
                    },
                );
            }
        }
    }
}

fn center([x, y, _, _]: [f32; 4]) -> [f32; 2] {
    [x + 8.0, y + 8.0]
}
fn highlight(draw: &mut dyn DrawContext, [x, y, _, _]: [f32; 4], color: u32) {
    draw.fill(
        [x - 1.0, y - 1.0, 18.0, 18.0],
        (color & 0xffffff)
            | if color == 0xffffffff {
                0x50000000
            } else {
                0x40000000
            },
    );
    for r in [
        [x - 1.0, y - 1.0, 18.0, 1.0],
        [x - 1.0, y + 16.0, 18.0, 1.0],
        [x - 1.0, y - 1.0, 1.0, 18.0],
        [x + 16.0, y - 1.0, 1.0, 18.0],
    ] {
        draw.fill(r, color);
    }
}
fn line(draw: &mut dyn DrawContext, [x, y]: [f32; 2], [ex, ey]: [f32; 2], color: u32) {
    let [w, h] = draw.size();
    if !crate::leap::hit([0.0, 0.0, w, h], [x, y]) || !crate::leap::hit([0.0, 0.0, w, h], [ex, ey])
    {
        return;
    }
    let length = (ex - x).hypot(ey - y);
    if length == 0.0 {
        return;
    }
    let dx = -(ey - y) / length * 0.5;
    let dy = (ex - x) / length * 0.5;
    draw.quad(
        [
            [x + dx, y + dy],
            [ex + dx, ey + dy],
            [ex - dx, ey - dy],
            [x - dx, y - dy],
        ],
        color,
    );
}
