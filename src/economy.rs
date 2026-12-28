//! Public, keyless market reads. No network or catalogue parsing in render hooks.
use mod_api::{ClientHost, ItemStack, Tag};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// Exact allowlist for the native asynchronous *cache* writer, not user state.
pub fn is_market_cache_file(path: &str) -> bool {
    matches!(
        path,
        "skyblock_core/market_bazaar.json"
            | "skyblock_core/market_lowest_bins.json"
            | "skyblock_core/market_items.json"
            | "skyblock_core/market_catalog.json"
            | "skyblock_core/market_recipes.json"
            | "skyblock_core/market_average.json"
    )
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub enabled: bool,
    pub browser: bool,
    pub profit: bool,
    pub croesus: bool,
    pub essence: bool,
    pub kismet: bool,
    pub columns: usize,
    pub rows: usize,
    pub npc: bool,
    pub bazaar_sell: bool,
    pub bazaar_buy: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            browser: true,
            profit: true,
            croesus: true,
            essence: true,
            kismet: false,
            columns: 9,
            rows: 0,
            npc: true,
            bazaar_sell: true,
            bazaar_buy: true,
        }
    }
}
impl Settings {
    pub fn item_list_enabled(&self) -> bool {
        self.enabled && self.browser
    }

    pub fn load(v: &Value) -> Self {
        let mut s = Self::default();
        let flag = |k: &str, d: bool| v.get(k).and_then(Value::as_bool).unwrap_or(d);
        s.enabled = flag("enabled", s.enabled);
        s.browser = flag("item_list", s.browser);
        s.profit = flag("chest_profit", s.profit);
        s.croesus = flag("croesus_profit", s.croesus);
        s.essence = flag("include_essence", s.essence);
        s.kismet = flag("include_kismet", s.kismet);
        s.npc = flag("npc_sell_price", s.npc);
        s.bazaar_sell = flag("bazaar_sell_price", s.bazaar_sell);
        s.bazaar_buy = flag("bazaar_buy_price", s.bazaar_buy);
        s.columns = v
            .get("columns")
            .and_then(Value::as_u64)
            .unwrap_or(9)
            .clamp(2, 18) as usize;
        s.rows = v.get("rows").and_then(Value::as_u64).unwrap_or(0).min(30) as usize;
        s
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Bazaar,
    Lowest,
    Items,
    Catalog,
    Recipes,
    Average,
}
fn source_needed(source: Source, settings: &Settings, clipboard: bool, previews: bool) -> bool {
    (settings.enabled && (settings.browser || !matches!(source, Source::Catalog | Source::Recipes)))
        || (clipboard && source == Source::Lowest)
        || (previews && matches!(source, Source::Catalog | Source::Items))
}
impl Source {
    const ALL: [Self; 6] = [
        Self::Bazaar,
        Self::Lowest,
        Self::Items,
        Self::Catalog,
        Self::Recipes,
        Self::Average,
    ];
    fn index(self) -> usize {
        self as usize
    }
    fn name(self) -> &'static str {
        match self {
            Self::Bazaar => "bazaar",
            Self::Lowest => "lowest_bins",
            Self::Items => "items",
            Self::Catalog => "catalog",
            Self::Recipes => "recipes",
            Self::Average => "average",
        }
    }
    fn url(self) -> &'static str {
        match self {
            Self::Bazaar => "https://api.findthesoft.com/bazaar",
            Self::Lowest => "https://api.findthesoft.com/lowest-bins",
            Self::Items => "https://api.hypixel.net/v2/resources/skyblock/items",
            Self::Catalog => {
                "https://raw.githubusercontent.com/SkyblockAPI/Repo/main/cloudflare/1_21_5/items.min.json"
            }
            Self::Recipes => {
                "https://raw.githubusercontent.com/SkyblockAPI/Repo/main/cloudflare/1_21_5/recipes.min.json"
            }
            Self::Average => "https://hysky.de/api/auctions/lowestbins/average?days=3",
        }
    }
    fn interval(self) -> Duration {
        Duration::from_secs(match self {
            Self::Bazaar => 20,
            Self::Lowest | Self::Average => 120,
            _ => 86400,
        })
    }
    fn stale_after(self) -> u64 {
        match self {
            Self::Bazaar | Self::Lowest | Self::Average => 600_000,
            _ => 172_800_000,
        }
    }
}
#[derive(Default)]
struct Status {
    pending: bool,
    next: Option<Instant>,
    stamp: u64,
    error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub material: String,
    pub lore: Vec<String>,
    pub components: Value,
    pub vanilla: bool,
    pub tags: String,
}
impl Entry {
    pub fn searchable(&self) -> String {
        format!("{} {} {}", self.name, self.id, self.lore.join(" ")).to_lowercase()
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Bazaar {
    pub buy: Option<f64>,
    pub sell: Option<f64>,
}
#[derive(Default)]
pub struct Market {
    pub bazaar: HashMap<String, Bazaar>,
    pub lowest: HashMap<String, f64>,
    pub average: HashMap<String, f64>,
    pub npc: HashMap<String, f64>,
    pub item_data: HashMap<String, Value>,
    pub entries: Vec<Entry>,
    pub recipes: Vec<Value>,
    pub recipes_revision: u64,
    pub revision: u64,
    pub entries_revision: u64,
    status: [Status; 6],
    catalog: Vec<Entry>,
    variants: Vec<Entry>,
    vanilla: Vec<Entry>,
}
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite() && *n >= 0.0)
}

impl Market {
    pub(crate) fn price_stamp(&self) -> (u64, [bool; 3]) {
        let now = now_ms();
        (
            self.revision,
            [Source::Bazaar, Source::Lowest, Source::Average].map(|source| {
                now.saturating_sub(self.status[source.index()].stamp) > source.stale_after()
            }),
        )
    }

    pub fn fresh_lowest_bin(&self, id: &str) -> Option<f64> {
        let source = Source::Lowest;
        if now_ms().saturating_sub(self.status[source.index()].stamp) > source.stale_after() {
            return None;
        }
        self.lowest
            .get(id)
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
    }

    pub fn sell(&self, id: &str) -> Option<f64> {
        if let Some(b) = self.bazaar.get(id) {
            b.sell
        } else {
            self.lowest.get(id).copied()
        }
    }
    pub fn replacement(&self, id: &str) -> Option<f64> {
        if let Some(b) = self.bazaar.get(id) {
            b.buy
        } else {
            self.average
                .get(id)
                .or_else(|| self.lowest.get(id))
                .copied()
        }
    }
    pub fn stale(&self, id: &str) -> bool {
        let source = if self.bazaar.contains_key(id) {
            Source::Bazaar
        } else {
            Source::Lowest
        };
        let s = &self.status[source.index()];
        now_ms().saturating_sub(s.stamp) > source.stale_after()
    }
    pub fn replacement_stale(&self, id: &str) -> bool {
        let source = if self.bazaar.contains_key(id) {
            Source::Bazaar
        } else if self.average.contains_key(id) {
            Source::Average
        } else {
            Source::Lowest
        };
        now_ms().saturating_sub(self.status[source.index()].stamp) > source.stale_after()
    }
    pub fn price_lines(&self, id: &str, count: u32, settings: &Settings) -> Vec<String> {
        let total = f64::from(count.max(1));
        let mut lines = Vec::new();
        let line = |label: &str, price: Option<f64>| {
            format!(
                "§6{label}: §e{}",
                price
                    .map(|p| format!("{} Coins", coins(p * total)))
                    .unwrap_or_else(|| "Unavailable".into())
            )
        };
        if let Some(b) = self.bazaar.get(id) {
            if settings.npc {
                lines.push(line("NPC Sell Price", self.npc.get(id).copied()));
            }
            if settings.bazaar_sell {
                lines.push(line("Bazaar Sell Price", b.sell));
            }
            if settings.bazaar_buy {
                lines.push(line("Bazaar Buy Price", b.buy));
            }
        } else if !id.starts_with("minecraft:") {
            lines.push(line("Lowest BIN Price", self.lowest.get(id).copied()));
        } else if settings.npc && self.npc.contains_key(id) {
            lines.push(line("NPC Sell Price", self.npc.get(id).copied()));
        }
        if self.stale(id) && !lines.is_empty() {
            lines.push("§9Market data unavailable / stale".into());
        }
        lines
    }
    fn rebuild_entries(&mut self) {
        self.entries = self
            .catalog
            .iter()
            .chain(self.variants.iter())
            .chain(self.vanilla.iter())
            .cloned()
            .collect();
        self.entries
            .sort_by_cached_key(|e| (e.name.to_lowercase(), e.id.clone()));
        let mut seen = std::collections::HashSet::new();
        self.entries.retain(|entry| seen.insert(entry.id.clone()));
        self.entries_revision += 1;
        self.revision += 1;
    }
    fn apply(&mut self, source: Source, v: &Value, received: u64) -> Result<(), String> {
        if v.get("success") == Some(&Value::Bool(false)) {
            return Err("API rejected the response".into());
        }
        let stamp = v
            .get("lastUpdated")
            .or_else(|| v.get("fetchedAt"))
            .and_then(Value::as_u64)
            .unwrap_or(received);
        match source {
            Source::Bazaar => {
                let products = v
                    .get("products")
                    .and_then(Value::as_object)
                    .ok_or("Missing bazaar products")?;
                let map = products
                    .iter()
                    .map(|(id, p)| {
                        (
                            id.clone(),
                            Bazaar {
                                buy: p.get("instantBuyPrice").and_then(number),
                                sell: p.get("instantSellPrice").and_then(number),
                            },
                        )
                    })
                    .collect::<HashMap<_, _>>();
                if map.is_empty() {
                    return Err("Empty bazaar response".into());
                }
                self.bazaar = map;
            }
            Source::Lowest | Source::Average => {
                let prices = v
                    .get("prices")
                    .unwrap_or(v)
                    .as_object()
                    .ok_or("Missing prices")?;
                let mut map = prices
                    .iter()
                    .filter_map(|(id, n)| Some((id.clone(), number(n)?)))
                    .collect::<HashMap<_, _>>();
                if source == Source::Lowest {
                    // Skysoft's lowest-bin API uses NEU-style variant keys,
                    // whereas Skyblocker valuation and Bazaar use API IDs.
                    let aliases = map
                        .iter()
                        .filter_map(|(id, price)| {
                            let (kind, tier) = id.rsplit_once(';')?;
                            let canonical = if kind.ends_with("_RUNE") {
                                format!("{kind}_{tier}")
                            } else {
                                let rarity =
                                    ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY", "MYTHIC"]
                                        .get(tier.parse::<usize>().ok()?)?;
                                format!("LVL_1_{rarity}_{kind}")
                            };
                            Some((canonical, *price))
                        })
                        .collect::<Vec<_>>();
                    map.extend(aliases);
                }
                if map.is_empty() {
                    return Err("Empty price response".into());
                }
                if source == Source::Lowest {
                    self.lowest = map;
                } else {
                    self.average = map;
                }
            }
            Source::Items => {
                let items = v
                    .get("items")
                    .and_then(Value::as_array)
                    .ok_or("Missing items")?;
                if items.is_empty() {
                    return Err("Empty item response".into());
                }
                self.item_data = items
                    .iter()
                    .filter_map(|i| Some((i.get("id")?.as_str()?.to_owned(), i.clone())))
                    .collect();
                self.npc = items
                    .iter()
                    .filter_map(|i| {
                        Some((
                            i.get("id")?.as_str()?.to_owned(),
                            number(i.get("npc_sell_price")?)?,
                        ))
                    })
                    .collect();
            }
            Source::Catalog => {
                let catalog = v.as_array().ok_or("Missing item catalog")?;
                let entries = catalog
                    .iter()
                    .filter_map(entry_from_json)
                    .collect::<Vec<_>>();
                if entries.is_empty() {
                    return Err("Empty item catalog".into());
                }
                self.catalog = entries;
                self.rebuild_entries();
            }
            Source::Recipes => {
                self.recipes = v
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or("Missing recipes")?
                    .clone();
                self.recipes_revision += 1;
                self.revision += 1;
            }
        }
        self.status[source.index()].stamp = stamp;
        self.status[source.index()].error = None;
        self.revision += 1;
        Ok(())
    }
}

struct Snapshot {
    value: Value,
    received: u64,
    cache: Result<Vec<u8>, String>,
}
impl Snapshot {
    fn prepare(value: Value, received: u64) -> Self {
        // Serialize on the fetch worker, without cloning the whole JSON tree.
        let mut document = serde_json::Map::new();
        document.insert("received".into(), Value::from(received));
        document.insert("data".into(), value);
        let mut document = Value::Object(document);
        let cache = serde_json::to_vec(&document).map_err(|error| error.to_string());
        let value = document["data"].take();
        Self {
            value,
            received,
            cache,
        }
    }
}
struct Reply {
    source: Source,
    result: Result<Snapshot, String>,
}
pub struct Economy {
    pub market: Market,
    loaded: bool,
    tx: mpsc::SyncSender<Reply>,
    rx: mpsc::Receiver<Reply>,
}
impl Default for Economy {
    fn default() -> Self {
        let (tx, rx) = mpsc::sync_channel(6);
        Self {
            market: Market::default(),
            loaded: false,
            tx,
            rx,
        }
    }
}
impl Economy {
    pub fn tick(
        &mut self,
        host: &dyn ClientHost,
        active: bool,
        settings: &Settings,
        clipboard: bool,
        previews: bool,
    ) {
        let autocomplete = crate::command_completion::enabled();
        if !active || (!settings.enabled && !clipboard && !previews && !autocomplete) {
            return;
        }
        if !self.loaded {
            self.loaded = true;
            if let Some(value) = crate::read_json(host, "skyblock_core:item_variants.json", None) {
                self.market.variants = value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(entry_from_json)
                    .collect();
            }
            self.market.vanilla = host
                .item_keys()
                .into_iter()
                .filter_map(|key| {
                    let id = mod_api::__private::item_key_id(key)?;
                    if !id.starts_with("minecraft:") || id == "minecraft:air" {
                        return None;
                    }
                    let name = ItemStack::of(key)
                        .display_name_plain(host)
                        .unwrap_or_else(|| id[10..].replace('_', " "));
                    Some(Entry {
                        id: id.to_owned(),
                        name,
                        material: id.to_owned(),
                        lore: vec![],
                        components: Value::Null,
                        vanilla: true,
                        tags: "vanilla".into(),
                    })
                })
                .collect();
            for source in Source::ALL {
                let path = format!("skyblock_core/market_{}.json", source.name());
                if let Some(v) = mod_api::ConfigPath::new(&path)
                    .ok()
                    .and_then(|p| host.data_files().read(&p).ok())
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                {
                    let stamp = v.get("received").and_then(Value::as_u64).unwrap_or(0);
                    if self.market.apply(source, &v["data"], stamp).is_ok()
                        && now_ms().saturating_sub(self.market.status[source.index()].stamp)
                            < source.interval().as_millis() as u64
                    {
                        self.market.status[source.index()].next =
                            Some(Instant::now() + source.interval());
                    }
                }
            }
            self.market.rebuild_entries();
        }
        while let Ok(reply) = self.rx.try_recv() {
            let source = reply.source;
            let index = source.index();
            self.market.status[index].pending = false;
            let result = reply.result.and_then(|snapshot| {
                self.market
                    .apply(source, &snapshot.value, snapshot.received)?;
                if let (Ok(path), Ok(bytes)) = (
                    mod_api::ConfigPath::new(&format!(
                        "skyblock_core/market_{}.json",
                        source.name()
                    )),
                    snapshot.cache,
                ) {
                    if let Err(e) = host.data_files().write(&path, &bytes) {
                        eprintln!("skyblock_core market cache: {e:?}");
                    }
                }
                Ok(())
            });
            let status = &mut self.market.status[index];
            status.next = Some(
                Instant::now()
                    + if result.is_ok() {
                        source.interval()
                    } else {
                        Duration::from_secs(60)
                    },
            );
            if let Err(error) = result {
                status.error = Some(error);
                eprintln!(
                    "skyblock_core: {} refresh failed: {:?}",
                    source.name(),
                    status.error
                );
            }
        }
        for source in Source::ALL {
            let autocomplete_source =
                autocomplete && matches!(source, Source::Bazaar | Source::Lowest | Source::Items);
            if !autocomplete_source && !source_needed(source, settings, clipboard, previews) {
                continue;
            }
            let status = &mut self.market.status[source.index()];
            if status.pending || status.next.is_some_and(|t| Instant::now() < t) {
                continue;
            }
            status.pending = true;
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let result = (|| -> Result<Value, String> {
                    let config = ureq::Agent::config_builder()
                        .tls_config(
                            ureq::tls::TlsConfig::builder()
                                .provider(ureq::tls::TlsProvider::NativeTls)
                                .build(),
                        )
                        .timeout_global(Some(Duration::from_secs(45)))
                        .max_redirects(2)
                        .build();
                    let agent: ureq::Agent = config.into();
                    let bytes = agent
                        .get(source.url())
                        .header("User-Agent", "SkyBlockCore/0.1 (public market data)")
                        .call()
                        .map_err(|e| e.to_string())?
                        .body_mut()
                        .with_config()
                        .limit(32 * 1024 * 1024)
                        .read_to_vec()
                        .map_err(|e| e.to_string())?;
                    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
                })();
                let result = result.map(|value| Snapshot::prepare(value, now_ms()));
                let _ = tx.send(Reply { source, result });
            });
        }
    }
}

pub fn plain_component(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(plain_component).collect(),
        Value::Object(o) => {
            let mut s = o
                .get("text")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if let Some(a) = o.get("extra").and_then(Value::as_array) {
                for v in a {
                    s.push_str(&plain_component(v));
                }
            }
            s
        }
        _ => String::new(),
    }
}
pub fn entry_from_json(v: &Value) -> Option<Entry> {
    let c = v.get("components")?;
    let data = &c["minecraft:custom_data"];
    let id = api_id_json(data)?;
    let name = crate::clean_zone_text(&plain_component(&c["minecraft:custom_name"]));
    if name.is_empty() {
        return None;
    }
    let lore = c["minecraft:lore"]
        .as_array()
        .into_iter()
        .flatten()
        .map(plain_component)
        .collect::<Vec<_>>();
    let tags = crate::clean_zone_text(&lore.join(" ")).to_lowercase();
    Some(Entry {
        id,
        name,
        material: v["id"].as_str()?.to_owned(),
        lore,
        components: c.clone(),
        vanilla: false,
        tags,
    })
}
pub(crate) fn custom_tag(stack: &ItemStack) -> Option<&Tag> {
    static KEY: std::sync::OnceLock<mod_api::Compound> = std::sync::OnceLock::new();
    let key = KEY.get_or_init(|| [("minecraft:custom_data".into(), Tag::End)].into());
    stack.components()?.as_nbt().get(key.first_key_value()?.0)
}

pub fn custom_data(stack: &ItemStack) -> Value {
    custom_tag(stack).map(tag_json).unwrap_or(Value::Null)
}
pub fn tag_json(t: &Tag) -> Value {
    match t {
        Tag::Byte(n) => json!(*n),
        Tag::Short(n) => json!(*n),
        Tag::Int(n) => json!(*n),
        Tag::Long(n) => json!(*n),
        Tag::Float(n) => json!(f32::from_bits(*n)),
        Tag::Double(n) => json!(f64::from_bits(*n)),
        Tag::String(s) => json!(s.to_string_lossy()),
        Tag::List(a) => a.iter().map(tag_json).collect(),
        Tag::Compound(o) => o
            .iter()
            .map(|(k, v)| (k.to_string_lossy(), tag_json(v)))
            .collect(),
        Tag::ByteArray(a) => json!(a),
        Tag::IntArray(a) => json!(a),
        Tag::LongArray(a) => json!(a),
        _ => Value::Null,
    }
}
pub fn api_id_json(data: &Value) -> Option<String> {
    let raw = data["id"].as_str()?;
    match raw {
        "ENCHANTED_BOOK" => {
            let (name, level) = data["enchantments"].as_object()?.iter().next()?;
            Some(format!(
                "ENCHANTMENT_{}_{}",
                name.to_uppercase(),
                level.as_u64()?
            ))
        }
        "PET" => {
            let p = if let Some(s) = data["petInfo"].as_str() {
                serde_json::from_str::<Value>(s).ok()?
            } else {
                data["petInfo"].clone()
            };
            Some(format!(
                "LVL_1_{}_{}",
                p["tier"].as_str()?,
                p["type"].as_str()?
            ))
        }
        "RUNE" | "UNIQUE_RUNE" => {
            let (name, level) = data["runes"].as_object()?.iter().next()?;
            Some(format!("{}_RUNE_{}", name.to_uppercase(), level.as_u64()?))
        }
        "ATTRIBUTE_SHARD" => Some(format!("SHARD_{}", data["type"].as_str()?)),
        "POTION" => Some(format!(
            "POTION_{}_{}",
            data["potion"].as_str()?.to_uppercase(),
            data["potion_level"].as_u64()?
        )),
        _ => Some(raw.into()),
    }
}
pub fn api_id(stack: &ItemStack) -> Option<String> {
    api_id_json(&custom_data(stack))
}
pub fn coins(n: f64) -> String {
    let rounded = n.abs().round() as u64;
    let raw = rounded.to_string();
    let mut out = String::new();
    if n < 0.0 {
        out.push('-');
    }
    for (i, c) in raw.chars().enumerate() {
        if i > 0 && (raw.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
/// Renderer-only stacks: never written into a menu or inventory.
pub fn icon(entry: &Entry, keys: &HashMap<String, mod_api::ItemKey>) -> Option<ItemStack> {
    let mut stack = ItemStack::of(*keys.get(&entry.material)?);
    if let Some(c) = entry.components.as_object() {
        let patch = c
            .iter()
            .filter(|(k, _)| {
                matches!(
                    k.as_str(),
                    "minecraft:custom_data"
                        | "minecraft:profile"
                        | "minecraft:dyed_color"
                        | "minecraft:enchantment_glint_override"
                )
            })
            .map(|(k, v)| (k.as_str().into(), json_tag(v)))
            .collect();
        let _ = stack.set_components(patch);
    }
    Some(stack)
}
fn json_tag(v: &Value) -> Tag {
    match v {
        Value::String(s) => Tag::String(s.as_str().into()),
        Value::Bool(b) => Tag::Byte(i8::from(*b)),
        Value::Number(n) => n
            .as_i64()
            .map(|n| {
                if let Ok(n) = i32::try_from(n) {
                    Tag::Int(n)
                } else {
                    Tag::Long(n)
                }
            })
            .unwrap_or_else(|| Tag::Double(n.as_f64().unwrap_or(0.0).to_bits())),
        Value::Array(a) => Tag::List(a.iter().map(json_tag).collect()),
        Value::Object(o) => Tag::Compound(
            o.iter()
                .map(|(k, v)| (k.as_str().into(), json_tag(v)))
                .collect(),
        ),
        _ => Tag::Compound(Default::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn item_list_respects_the_master_switch_independently_of_chest_profit() {
        for enabled in [false, true] {
            for item_list in [false, true] {
                for chest_profit in [false, true] {
                    let settings = Settings::load(&json!({
                        "enabled": enabled,
                        "item_list": item_list,
                        "chest_profit": chest_profit,
                    }));
                    assert_eq!(settings.item_list_enabled(), enabled && item_list);
                    assert_eq!(settings.profit, chest_profit);
                }
            }
        }
    }

    #[test]
    fn clipboard_and_storage_metadata_do_not_depend_on_item_list_or_economy_switch() {
        let mut settings = Settings::default();
        settings.enabled = false;
        settings.browser = false;
        assert!(source_needed(Source::Lowest, &settings, true, false));
        assert!(!source_needed(Source::Bazaar, &settings, true, false));
        assert!(source_needed(Source::Catalog, &settings, false, true));
        assert!(!source_needed(Source::Recipes, &settings, false, true));
    }
    #[test]
    fn clipboard_requires_fresh_lowest_bins_not_bazaar_or_old_cached_prices() {
        let mut m = Market::default();
        m.apply(
            Source::Lowest,
            &json!({"prices":{"HYPERION":1_000_000}}),
            now_ms(),
        )
        .unwrap();
        assert_eq!(m.fresh_lowest_bin("HYPERION"), Some(1_000_000.0));
        assert_eq!(m.fresh_lowest_bin("MISSING"), None);
        m.status[Source::Lowest.index()].stamp = now_ms() - 600_001;
        assert_eq!(m.fresh_lowest_bin("HYPERION"), None);
    }

    #[test]
    fn generated_skysoft_variants_cover_real_enchantment_and_pet_metadata() {
        let values: Value =
            serde_json::from_str(include_str!("../data/skyblock_core/item_variants.json")).unwrap();
        let entries = values
            .as_array()
            .unwrap()
            .iter()
            .filter_map(entry_from_json)
            .collect::<Vec<_>>();
        assert!(
            entries
                .iter()
                .any(|e| e.id == "ENCHANTMENT_ULTIMATE_LEGION_5")
        );
        assert!(entries.iter().any(|e| e.id == "LVL_1_LEGENDARY_SPIRIT"));
        assert!(entries.len() > 1000);
    }
    #[test]
    fn tooltip_lines_do_not_leak_extra_price_types_and_respect_bazaar_toggles() {
        let mut m = Market::default();
        m.apply(
            Source::Lowest,
            &json!({"prices":{"HYPERION":1000}}),
            now_ms(),
        )
        .unwrap();
        m.npc.insert("HYPERION".into(), 100.0);
        assert_eq!(
            m.price_lines("HYPERION", 1, &Settings::default()),
            vec!["§6Lowest BIN Price: §e1,000 Coins"]
        );
        m.apply(
            Source::Bazaar,
            &json!({"products":{"GOLD":{"instantBuyPrice":10.0,"instantSellPrice":9.0}}}),
            now_ms(),
        )
        .unwrap();
        let settings = Settings {
            npc: false,
            bazaar_buy: false,
            ..Settings::default()
        };
        assert_eq!(
            m.price_lines("GOLD", 3, &settings),
            vec!["§6Bazaar Sell Price: §e27 Coins"]
        );
    }
    #[test]
    fn market_direction_matches_skysoft_not_buy_sell_order_names() {
        let mut m = Market::default();
        m.apply(Source::Bazaar,&json!({"success":true,"products":{"ESSENCE_WITHER":{"instantBuyPrice":12.5,"instantSellPrice":9.0}}}),now_ms()).unwrap();
        assert_eq!(m.sell("ESSENCE_WITHER"), Some(9.0));
        assert_eq!(m.replacement("ESSENCE_WITHER"), Some(12.5));
        let lines = m.price_lines("ESSENCE_WITHER", 2, &Settings::default());
        assert!(lines[1].contains("18 Coins"));
        assert!(lines[2].contains("25 Coins"));
        assert!(!lines.iter().any(|l| l.contains("Lowest BIN")));
    }
    #[test]
    fn failed_refresh_preserves_prices_and_missing_is_not_zero() {
        let mut m = Market::default();
        m.apply(
            Source::Lowest,
            &json!({"prices":{"HYPERION":1000}}),
            now_ms(),
        )
        .unwrap();
        assert!(
            m.apply(Source::Lowest, &json!({"success":false}), now_ms())
                .is_err()
        );
        assert_eq!(m.sell("HYPERION"), Some(1000.0));
        assert_eq!(m.sell("UNKNOWN"), None);
    }
    #[test]
    fn variant_ids_use_metadata_not_display_names() {
        assert_eq!(
            api_id_json(&json!({"id":"ENCHANTED_BOOK","enchantments":{"ultimate_wise":5}}))
                .as_deref(),
            Some("ENCHANTMENT_ULTIMATE_WISE_5")
        );
        assert_eq!(
            api_id_json(&json!({"id":"RUNE","runes":{"music":3}})).as_deref(),
            Some("MUSIC_RUNE_3")
        );
        assert_eq!(
            api_id_json(
                &json!({"id":"PET","petInfo":"{\"tier\":\"LEGENDARY\",\"type\":\"SPIRIT\"}"})
            )
            .as_deref(),
            Some("LVL_1_LEGENDARY_SPIRIT")
        );
    }
    #[test]
    fn skysoft_neu_market_variants_match_canonical_catalog_ids() {
        let mut m = Market::default();
        m.apply(
            Source::Lowest,
            &json!({"prices":{"SPIRIT;4":4_000_000,"MUSIC_RUNE;3":90_000_000}}),
            now_ms(),
        )
        .unwrap();
        assert_eq!(m.sell("LVL_1_LEGENDARY_SPIRIT"), Some(4_000_000.0));
        assert_eq!(m.sell("MUSIC_RUNE_3"), Some(90_000_000.0));
    }
    #[test]
    fn price_refresh_does_not_force_item_browser_reindex() {
        let mut m = Market::default();
        let before = m.entries_revision;
        m.apply(
            Source::Bazaar,
            &json!({"products":{"GOLD":{"instantBuyPrice":10.0,"instantSellPrice":9.0}}}),
            now_ms(),
        )
        .unwrap();
        assert_eq!(m.entries_revision, before);
        assert!(m.revision > before);
        m.rebuild_entries();
        assert_eq!(m.entries_revision, before + 1);
    }
    #[test]
    fn only_disposable_market_snapshots_use_the_async_cache_writer() {
        for source in Source::ALL {
            assert!(is_market_cache_file(&format!(
                "skyblock_core/market_{}.json",
                source.name()
            )));
        }
        assert!(!is_market_cache_file("skyblock_core/room_debug.log"));
        assert!(!is_market_cache_file("skyblock_core/settings.json"));
        assert!(!is_market_cache_file(
            "skyblock_core/market_bazaar.json.tmp"
        ));
        assert!(!is_market_cache_file("other/market_bazaar.json"));
    }
    #[test]
    fn snapshot_serializes_the_cache_on_the_fetch_worker() {
        let value = json!({"products":{"GOLD":{"instantBuyPrice":10.0}}});
        let snapshot = Snapshot::prepare(value.clone(), 1234);
        let cached: Value = serde_json::from_slice(&snapshot.cache.unwrap()).unwrap();
        assert_eq!(cached["received"], 1234);
        assert_eq!(cached["data"], value);
        assert_eq!(snapshot.value, value);
        assert_eq!(snapshot.received, 1234);
    }
}
