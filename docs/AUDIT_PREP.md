# SkyCore — audit lecture seule pour reprise

Archive de l’audit du 21 décembre 2026 à 02:10 CET. Les lignes et les
recommandations ci-dessous décrivent le code avant optimisation. Voir
[le tracker](OPTIMIZATION_TRACKER.md) et [l’architecture](ARCHITECTURE.md)
pour l’état actuel.

## Point exact du bug Item List

- `src/economy.rs:24-35,55-66` : `Settings` possède déjà `browser`, chargé depuis `economy.item_list`.
- `src/settings_schema.rs:285-290` : l’UI expose déjà `Economy` et `Item List` comme toggles distincts.
- `src/lib.rs:8955-8972`, fonction `State::screen_render_post` dans `impl Hooks for State` : le bloc teste seulement `config.economy.enabled` à la ligne 8958 puis appelle toujours `item_browser.render` à 8966. C’est le bug principal : `item_list=false` n’est pas consulté ici.
- `src/lib.rs:9614-9619`, `client_tick_post` : `Browser::init` est conditionné par `config.economy.enabled`, pas par `browser`; vérifier que le correctif garde les usages indépendants (tooltips, previews, clipboard) et ne désactive pas des sources nécessaires.
- `src/item_browser.rs:305-307` possède déjà un garde `self.settings.browser`; il ne suffit pas car le rendu est tout de même appelé chaque frame et son état peut avoir été initialisé avec d’autres settings.

## Modules et tailles

Plus gros fichiers (lignes) : `src/lib.rs` 10 705 ; `src/settings_ui.rs` 1 269 ; `src/skysoft_hud.rs` 1 193 ; `src/item_browser.rs` 1 120 ; `src/storage_viewer.rs` 1 016 ; `src/dungeon_splits.rs` 965 ; `src/economy.rs` 943 ; `src/devices.rs` 942 ; `src/terminals.rs` 852 ; `src/skysoft_pet.rs` 828 ; `src/chat_tabs.rs` 791 ; `src/map_style.rs` 713 ; `src/chat_compaction.rs` 670 ; `src/party_finder.rs` 627 ; `src/party_helper.rs` 606 ; `src/inventory.rs` 588 ; `src/skysoft_pet_render.rs` 568 ; `src/blood_camp.rs` 568 ; `src/valuation.rs` 513 ; `src/chest_profit.rs` 486 ; `src/leap_ui.rs` 465.

`src/lib.rs` concentre les hooks d’événements, la configuration, les puzzles et le rendu. Le reste est déjà largement découpé par domaine ; éviter une refactorisation massive avant le correctif mesuré.

## Item List / Economy : allocations et travaux chauds

- `src/item_browser.rs:143-190`, `search` : `to_lowercase`, tokens `Vec<String>`, `Entry::searchable()` (elle-même `format!` + `lore.join` à `src/economy.rs:160-162`), nom lowercase et `format!(" {t}")` à chaque entrée quand l’index est invalidé. Pré-calculer les tokens/champs normalisés dans le catalogue et ne recalculer que sur changement de requête/catalogue.
- `src/item_browser.rs:262-279`, `Browser::update` : bon point d’invalidation par `entries_revision`, mais `self.search_revision = self.query.clone()` et `search` recrée tout l’index de résultats. Remplacer par un cache explicite réutilisable si le profilage confirme le coût.
- `src/item_browser.rs:284-290`, `Browser::icon` : cache d’icônes existant, mais retourne `.cloned()` à chaque slot rendu. Évaluer une API de dessin par référence ou un cache de handles compatible avec `DrawContext`.
- `src/item_browser.rs:317-323`, `Browser::render` : crée `indices: Vec<usize>` à chaque frame ; utiliser une plage calculée (`skip/take` ou indices directs) sans allocation.
- `src/item_browser.rs:324-339` : boucle visible correcte conceptuellement, mais `rarity_color` à `971-984` fait `e.lore.join(" ")` par slot et les icônes sont clonées.
- `src/item_browser.rs:353` : `format!("{}/{}")` par frame ; conserver une chaîne mutée/cache ou ne la recalculer que page/pages changent.
- `src/item_browser.rs:402-427` : survol construit `Vec<String>`, clones de lore et `Vec<Text>` par frame tant que le curseur reste sur l’item ; mettre en cache le tooltip statique par `entry/revision`, et garder les lignes de prix dynamiques séparées.
- `src/item_browser.rs:429-448` : `query.to_lowercase()` et `display_name_plain`/scan de tous les slots inventaire par frame lorsque `highlight_inventory` est actif ; invalider sur query ou snapshot d’inventaire.
- `src/item_browser.rs:775-969`, `render_viewer` : `links.clear()` puis reconstruit ; `selected_entry(...).cloned()` ; recettes filtrées en `Vec`, `format!` des lignes et recherche linéaire `m.entries.iter().position` pour chaque ligne. Créer un index ID→entrée et une vue de recettes invalidée par entrée/recipe revision.
- `src/item_browser.rs:986-1029`, `recipe_ingredients` : HashMap/Vec recréés à chaque affichage de détail ; cache par identité de recette et révision des recettes.
- `src/economy.rs:274-287`, `Market::rebuild_entries` : clones de toutes les entrées, `to_lowercase`, clones de clés et `HashSet`; déjà correctement séparé des mises à jour de prix par `entries_revision`, ne pas régresser cela.
- `src/economy.rs:243-272`, `Market::price_lines` : allocations légitimes mais dynamiques ; ne pas les mettre en cache au-delà de la révision/prix courante.
- `src/economy.rs:594-637`, parsing de catalogue : `plain_component`, `lore.join`, `components.clone` ; effectuer seulement lors de l’update catalogue, pas dans le rendu.
- `src/economy.rs:724-743`, `icon` : construction de `ItemStack` et patch de tags ; le cache Browser existe, mais doit être invalidé explicitement lors d’une mise à jour des entrées/keys.
- `src/economy.rs:670-707`, `api_id_json` : `serde_json::from_str` pour certains pets et `format!`; appelé pour tooltip/inventaire, à examiner avec cache par stack/composants si une identité fiable existe.

## Autres hot paths à inspecter précisément

- `src/lib.rs:8291-8332` `screen_render_pre` : prend plusieurs mutex et rend storage/viewer dans le chemin de frame.
- `src/lib.rs:8910-8977` `screen_render_post` : inventory buttons, chest profit, item browser et tooltips sur chaque rendu d’écran ; garder les gardes de settings avant lock/rendu.
- `src/lib.rs:9460-9666` `client_tick_post` : tick global economy, party, HUD, terminals, dungeon score et snapshots ; vérifier invalidations plutôt que déplacer du travail au render.
- `src/lib.rs:10255-10703` `render_level_stage` : collecte de lignes/quads et rendu des devices, dragons, boss, puzzles ; le commentaire à 10511 signale un ancien scan de ~20k lectures par frame, contrôler que l’invalidation actuelle reste effective.
- `src/terminals.rs:456-545`, `Terminals::render` : `Grid::new` et `GuiDraw` temporaires à chaque frame ; mettre en cache uniquement la géométrie dépendant de taille/type, pas l’état de slot.
- `src/inventory.rs:427-545`, `Inventory::render` : calculs de lignes et `gui_tooltip` dans le rendu ; inspecter le changement d’état hover.
- `src/storage_viewer.rs:660-849`, `Viewer::render` : nombreuses passes et `gui_draw_item_with`; vérifier les pages/slots inchangés.
- `src/skysoft_hud.rs:231-314` `tick` et `641-808` rendu : snapshots/textes/items ; profiler avant cache.
- `src/dungeon_splits.rs:365-727` tick/layout/draw : `Vec<GuiDraw>` de layout ; layout peut être invalidé par style/taille/texte.
- `src/map_style.rs:353-595` : construction de `Vec<GuiDraw>` de minimap et labels ; cache possible par image/style/pose.
- `src/chat_tabs.rs:535-591` : largeur de labels et positions recalculées en render ; invalider au changement de canaux/taille.
- `src/skysoft_pet_render.rs:299-411` : rendu d’icônes et texte ; ligne 408 crée `Vec` de ticks par frame.
- `src/item_tooltips.rs:64-132` et `140-207` : lignes/mesures et `to_string` par caractère ; cache des métriques statiques.

## Plan modulaire concret, sans bloat

1. Corriger d’abord le garde dans `lib.rs`, puis tester la matrice `enabled × item_list × chest_profit`.
2. Dans `economy.rs`, enrichir `Entry` avec les champs normalisés nécessaires à la recherche/rendu et faire de `entries_revision` l’unique invalidateur statique. Ne pas mélanger prix et catalogue.
3. Dans `item_browser.rs`, introduire un petit état `CatalogViewCache` local au Browser : résultats, page visible, icônes, tooltip statique, index de recettes. API minimale, pas de nouveau crate.
4. Garder `Layout` comme géométrie écran et ajouter seulement une invalidation par taille/rect/settings ; remplacer `indices Vec` par bornes de page.
5. Si `lib.rs` reste difficile à maintenir après ces changements, extraire uniquement les hooks screen (`screen_hooks.rs`) et le rendu dungeon (`dungeon_render.rs`) en conservant les types/état dans `lib.rs`. Ne pas déplacer les puzzles sans couverture.
6. Pour chaque lot : test ciblé puis `cargo test`, tracker, commit atomique. Mesurer au minimum allocations évidentes éliminées et compte d’entrées visitées ; ne pas annoncer un gain FPS non mesuré en jeu.

## Tests et non-régression à ajouter

- `Settings::load` conserve `browser=false` lorsque `enabled=true`.
- Une décision de rendu Item List est fausse avec `item_list=false` et vraie avec `item_list=true`, quelle que soit `chest_profit`.
- Changement de prix ne change pas `entries_revision`, mais changement de catalogue invalide résultats/icônes.
- Recherche répétée inchangée réutilise le résultat ; requête, favoris et catalogue invalident correctement.
- Pagination ne produit que `columns × rows` appels de slot visibles et ne crée pas de `Vec` d’indices.
- Prix modifiés apparaissent dans tooltip sans réutiliser une ligne de prix obsolète.
- En jeu : économie activée/item list désactivée ; économie activée/item list activée ; inventaire vanilla, coffre, auction, storage, Croesus ; hover bord droit si retenu ; FPS avant/après ; donjons, terminaux, minimap, puzzles, HUD.

## Inventaire complet des fonctions prioritaires

- `economy.rs` : `is_market_cache_file`, `Settings::{default,load}`, `source_needed`, `Source::{index,name,url,interval,stale_after}`, `Entry::searchable`, `now_ms`, `number`, `Market::{fresh_lowest_bin,sell,replacement,stale,replacement_stale,price_lines,rebuild_entries,apply}`, `Snapshot::prepare`, `Economy::{default,tick}`, `plain_component`, `entry_from_json`, `custom_data`, `tag_json`, `api_id_json`, `api_id`, `coins`, `icon`, `json_tag` et les tests du module.
- `item_browser.rs` : `Layout::{create,slot,page_size}`, `Browser::default`, `search`, `Browser::{init,save,close,viewer,suppress_tooltip,update,selected_entry,icon,render,open,click,release,char_typed,key,scroll,viewer_rect,render_viewer}`, `rarity_color`, `recipe_ingredients`, `ingredient`, `recipe_output` et les tests du module.
- Entrées appelantes principales : `State::{screen_render_pre, screen_key_pressed_pre, screen_mouse_button_pressed_pre, render_tooltip_pre, screen_char_typed_pre, screen_mouse_button_released_pre, screen_mouse_scrolled_pre, screen_render_post, screen_render_foreground, screen_closing, client_tick_post}` dans `lib.rs`; `economy::custom_data/api_id/price_lines` sont aussi consommées par `item_tooltips.rs`, `valuation.rs`, `auction_clipboard.rs`, `storage_viewer.rs` et `skysoft_pet.rs`.

## Dépendances et invalidations à préserver

`client_tick_post` charge/actualise `Economy::market`; les réponses réseau passent par `Snapshot` puis `Market::apply`. Les catalogues/items/recipes modifient `entries_revision` ou `revision`; les prix doivent seulement modifier `revision`. `Browser::update` dépend de `entries_revision`, `query` et `favorites`; les icônes dépendent de l’entrée et des `ItemKey`; les recettes dépendent de `Market::recipes`. Le rendu screen-post utilise le market et `ScreenView`; les interactions clavier/souris appellent `update` avant leur décision. Toute séparation doit éviter de verrouiller `economy` et `item_browser` dans un ordre différent selon les hooks.

## Corrections prêtes à appliquer (lignes actuelles, avant toute modification)

Les extraits ci-dessous sont des instructions de diff, pas des changements appliqués. Après chaque lot, rechercher les symboles plutôt que faire confiance aux numéros si un fichier a bougé.

### Lot S1 — garde du toggle Item List

- **Cause** : `src/lib.rs:8958-8971`, `screen_render_post`, appelle `item_browser.render` dans le même `if config.economy.enabled` que le profit. `Settings::browser` existe et est chargé à `src/economy.rs:55-73`, mais le hook ne le lit pas.
- **Correction minimale prête à appliquer** : conserver le bloc chest-profit inchangé et entourer uniquement l’appel browser :
  ```diff
  -                self.item_browser.lock().unwrap().render(
  -                    host, event.draw, event.screen, &economy.market,
  -                );
  +                if config.economy.browser {
  +                    self.item_browser.lock().unwrap().render(
  +                        host, event.draw, event.screen, &economy.market,
  +                    );
  +                }
  ```
  Le garde parent `economy.enabled` reste volontairement présent : `item_list` est indépendant de `chest_profit`, `croesus` et des flags de prix, pas du master economy. Si l’intention produit exige qu’`item_list=true` survive aussi à `enabled=false`, déplacer l’appel dans un second `if config.economy.browser`, mais ajouter d’abord la matrice de tests et ne pas deviner.
- **Garde d’initialisation** : `src/lib.rs:9614-9619` initialise le Browser dès que `config.economy.enabled`. Ne pas initialiser/rendre à chaque frame ; autoriser cette initialisation unique tant que les tooltips, previews et clipboard peuvent avoir besoin du market.
- **Régression connexe** : `src/lib.rs:8323-8331` rend le viewer même avant le garde Item List. Le viewer ne peut normalement être ouvert que par l’Item List ; pour une désactivation runtime, ajouter un `close()` ou un garde `browser` avant `viewer()` afin de ne pas conserver une fiche ouverte après décochage.

### Lot S2 — données statiques et recherche

- **`src/economy.rs:149-162`** : ajouter à `Entry` des champs privés `search_text: String`, `name_lower: String`, `rarity: u32` remplis une seule fois dans `entry_from_json` et dans les entries vanilla. `Entry::searchable()` doit retourner `&str` (ou supprimer la méthode) au lieu de `format!` + `lore.join` à chaque comparaison. Diff conceptuel :
  ```diff
  - pub fn searchable(&self) -> String { format!(...).to_lowercase() }
  + pub(crate) fn searchable(&self) -> &str { &self.search_text }
  ```
  Vérifier tous les constructeurs de test (`src/item_browser.rs:1091-1099`) et leur fournir les champs ou un constructeur `Entry::test`.
- **`src/item_browser.rs:143-190`** : `search` est intentionnellement O(entries) seulement quand query/favoris/catalogue changent. Remplacer `e.searchable()` par la référence pré-calculée, `e.name.to_lowercase()` par `e.name_lower`, et `format!(" {t}")` par un test de frontière de mot (ou pré-calculer les préfixes). Garder le ranking et l’ordre de favoris identiques ; le test `search_supports_source_tags_words_and_case` doit rester oracle.
- **`src/item_browser.rs:262-279`** : conserver `entries_revision` comme invalidateur statique. Ajouter `favorites_revision` ou incrémenter explicitement `revision` lors de `A`/favoris ; aujourd’hui `self.revision = u64::MAX` force un rebuild mais mélange catalogue et préférences.
- **`src/item_browser.rs:284-290`** : le cache d’icônes est déjà correct conceptuellement. Ne pas supprimer `.cloned()` sans vérifier l’API `DrawContext::item_stack`; si elle exige `&ItemStack`, ajouter une méthode de lookup qui emprunte, sinon conserver le clone et mesurer avant de complexifier.

### Lot S3 — rendu sans allocations par frame

- **`src/item_browser.rs:317-324`** : supprimer `indices: Vec<usize>` ; calculer `start = page * page_size`, puis itérer `self.results[start..end].iter().enumerate()`. C’est le diff le plus sûr et ne change pas la géométrie.
- **`src/item_browser.rs:328` et `src/item_browser.rs:971-984`** : remplacer `rarity_color(e)` qui joint la lore à chaque slot par `e.rarity_color` précalculé dans l’Entry. Ajouter un test pour MYTHIC/LEGENDARY/EPIC/RARE/UNCOMMON/default.
- **`src/item_browser.rs:353-359`** : stocker `page_label: String` et `page_label_key: (usize,usize)` dans Browser, ou recalculer seulement lorsque `(page,pages)` change. Ne pas tenter une API de texte statique qui change les dimensions.
- **`src/item_browser.rs:402-427`** : séparer le tooltip statique (nom/lore/instruction/estimation de valeur) des lignes de prix dynamiques. Cache clé `(entry_id, entries_revision, valuation_revision)` pour la partie statique ; appeler `Market::price_lines` à chaque survol ou sur une révision de prix. Ne jamais mettre `lowest/bazaar/npc` dans un cache long.
- **`src/item_browser.rs:429-448`** : mémoriser `query_lower` et un snapshot des noms d’inventaire par changement de query/menu/inventaire ; ne pas appeler `display_name_plain`, `to_lowercase` et `slot_boxes` à chaque frame de surlignage.

### Lot S4 — viewer recettes et fiches

- **`src/item_browser.rs:775-885`** : ajouter un cache de recettes indexé par `(entry.id, recipes_revision, tab)` ; stocker des indices ou références stables, pas des `Vec<Value>` recréés. Pré-calculer `recipe_ingredients` une fois lors de `Market::apply(Source::Recipes)` et construire `id -> Vec<recipe_index>`.
- **`src/item_browser.rs:816`** : supprimer `selected_entry(...).cloned()` si les appels de dessin acceptent des références ; sinon conserver le clone temporaire et mesurer, car il protège les emprunts mutables de `self.icon`.
- **`src/item_browser.rs:897-953`** : cache des libellés de recette et des lignes statiques ; les coûts/prix doivent être recalculés à partir du market courant. Les lignes visibles restent clippées comme actuellement à `915-918`.
- **`src/item_browser.rs:986-1044`** : `recipe_ingredients` recrée HashMap/Vec ; déplacer le calcul vers l’apply catalogue/recipes et tester patterns, inputs, pet tiers et quantités. Ne pas cacher une recette si `Market::recipes` a changé.

### Lot S5 — chemins chauds hors Item List

- **`src/lib.rs:9460-9666`** : `client_tick_post` fait les ticks et, à `9650-9672`, reconstruit carte/labels au plus toutes les 300 ms. Garder cette fréquence, mais invalider par `(map_id, colors hash, style revision)` avant `render_pixels_and_labels`; ne pas retarder les observations serveur.
- **`src/lib.rs:10255-10703`** : le rendu alloue `lines/quads` à `10288-10289`, clone plusieurs snapshots (`10275-10279`, puis chaque puzzle), et scanne les waypoints à `10665-10699`. Réutiliser des buffers seulement si l’API autorise un buffer de frame dans `State`; sinon réserver avec une estimation et mesurer. Pré-calculer `Point` filtrés par room/category lors du changement de projection/config, puis appliquer seulement distance/hidden au frame.
- **`src/lib.rs:10510-10518`** : cinq lectures Water Board par frame sont déjà la réduction documentée de l’ancien scan ~20k ; ne pas les supprimer, mais les cacher par `(projection_scope, last_water_scan)` et invalider sur changement de snapshot/hover.
- **`src/lib.rs:5094-5147`** : `scan_core` lit jusqu’à 130 niveaux et fabrique `String`/`Vec`; son appel doit rester borné par `last_room_scan`/`last_tile_refresh`. Ne pas optimiser en cache global sans inclure LevelRef, position de tuile et état de blocs.
- **`src/terminals.rs:456-545`** : `Grid::new` et `GuiDraw` temporaires à chaque frame ; mettre en cache seulement la géométrie `(kind,size,settings_revision)`, garder labels/états de slots dynamiques.
- **`src/storage_viewer.rs:660-849`** : cache déjà partiel des pages/items ; mesurer avant de déplacer le rendu. Invalider sur page, slots reçus, taille écran et mouse hover.
- **`src/skysoft_pet_render.rs:408-409`** : la liste `ticks` est recréée par frame ; stocker les ticks avec `frames` et calculer l’index directement. Vérifier animation et test existant avant changement.
- **`src/item_tooltips.rs:160-207`** : `to_string` par caractère et styles clonés ; conserver le rendu identique, mettre en cache les largeurs/segments uniquement pour la même ligne et même scale.
- **`src/map_style.rs:496-595`** et **`src/dungeon_splits.rs:629-727`** : les `Vec<GuiDraw>` sont reconstruits ; cache par image/style/texte/taille, jamais par mouse hover si les highlights changent.
- **`src/lib.rs:4823-4979`** : parsing zone/tab utilise `clean_zone_text`, lowercase et Strings au tick. Créer un snapshot tab avec hash/epoch et ne reparser que si le texte change ; préserver les transitions de zone.

## Tests unitaires exacts à ajouter

### Toggle et portée economy

1. Dans `src/economy.rs` : `settings_load_keeps_item_list_independent` — JSON `{enabled:true,item_list:false,chest_profit:true}` donne `enabled=true,browser=false,profit=true`; inverse idem.
2. Dans `src/lib.rs` ou un helper pur dédié : matrice `economy_enabled × item_list × chest_profit` vérifiant que le browser est dessiné exactement quand la règle choisie le permet, et que chest profit reste indépendant.
3. Test de fermeture : un Browser ouvert puis `settings.browser=false` ne laisse ni layout ni viewer rendu au hook suivant.

### Cache statique

4. `Entry::searchable` renvoie la même chaîne normalisée après plusieurs appels sans allocation observable par instrumentation de test (au minimum comparer pointeur/valeur si le champ devient `String` stocké).
5. Recherche identique deux fois : `entries_revision`, query et favoris inchangés conservent le même `results`/compteur de rebuild ; query, favori et catalogue invalident chacun séparément.
6. Pagination : pour `columns=3, rows=2`, une page de 100 entrées visite exactement 6 indices, la dernière page ne visite que le reste et aucun index hors limite.
7. Icône : deux rendus de la même entrée ne reconstruisent pas le patch de composants ; changement de `entries_revision` invalide l’icône.
8. Rareté : toutes les cinq lore colors et fallback donnent le même ARGB qu’avant.

### Prix non figés

9. Appliquer catalogue puis prix Bazaar/Lowest : `entries_revision` reste identique, mais `revision` change et `price_lines` reflète immédiatement le nouveau prix.
10. Mettre à jour un prix après construction d’un tooltip statique : la ligne de prix change, l’icône/lore ne sont pas reconstruits.
11. Donnée périmée : prix vieux de plus de `stale_after` donne la ligne stale ; aucun cache de tooltip ne masque cette information.
12. Échec de refresh : les anciens prix restent visibles selon la politique actuelle, sans remplacer une valeur absente par zéro.

### Chemins chauds

13. `screen_render_post` avec economy active/item list désactivée : `Browser::render` n’est pas appelé ; avec item list activée : il l’est.
14. Map identique deux frames : `render_pixels_and_labels` n’est appelé qu’une fois jusqu’au changement de pixels/style/map id.
15. Water Board : même projection/snapshot ne relit pas les cinq blocs avant invalidation ; changement de scope force une lecture.
16. Terminal : même type/taille réutilise la géométrie, changement de type/taille la reconstruit.
17. Waypoints : changement de mouse ne reconstruit pas l’index room/category, mais change correctement le clipping/hover.

## Découpage proposé de `src/lib.rs` (seulement après S1–S4)

Objectif : réduire le fichier sans créer une architecture abstraite. Les modules restent privés, les fonctions restent proches de leurs types, et les dépendances passent par des types explicites.

1. **`src/core_exports.rs` (lignes 1–115)** — déclarations de modules et `pub use`. Ne déplacer que les exports réellement publics ; dépendance vers tous les modules, donc faire en dernier ou garder cette table dans `lib.rs`.
2. **`src/core_state.rs` (lignes 117–365 et 1069–1290)** — statiques globaux, `ClientMapMarker`, snapshots, `HudState`, `DungeonKeys`, `State`, `Default`, petits accès atomiques. Dépend de `Config`, `RoomInfo`, états puzzles : prévoir `pub(super)` et déplacer les types partagés avant les implémentations.
3. **`src/core_config.rs` (types `ConfigStore`/`Config` lignes 475–553, configuration lignes 1328–1589)** — `Config`, `ConfigStore` si autonome, `bool_field`, `load_config`, `config_from_value`. Dépendances : tous les `Settings::load`, `Style::load`, `mod_api`, `read_json`; aucun hook direct.
4. **`src/map_pipeline.rs` (types map ~228–365, lignes 807–1089)** — snapshots map, couleurs, runs, `received_dungeon_map`, debug. Dépendances : `map_style`, `ClientMapSnapshot`, `Config`; appelé par tick et GUI map.
5. **`src/room_pipeline.rs` (lignes 1592–2460, 5040–5346, 7084–7280)** — chargement rooms/points, signatures, scans cores, projection, doors, waypoints. Dépendances : `State` seulement via arguments ou petits getters ; préserver invalidation `last_*`.
6. **`src/puzzle_state.rs` (types états + lignes 2587–4470)** — Weirdos, Boulder, Beams, TTT, Ice, Quiz, Water, parsers/scans et invalidations. Dépendances : `RoomProjection`, `State` snapshots ; rendu reste dans hook.
7. **`src/hud_parsers.rs` (lignes 4488–5058)** — filtres, zone, score, chat/tab parsing, terminal title helpers. Dépendances : `Config`, `HudState`, `DungeonKeys`; tests purs.
8. **`src/hooks.rs` (lignes 8189–10704)** — unique `impl Hooks for State`, séparé en sous-fonctions privées par hook si le macro Horizon accepte `impl` dans un module. Dépendances fortes à `State`, tous les modules ; c’est le dernier déplacement et il ne doit pas introduire de second état.

**Alternative sans risque/bloat** : ne créer que `src/item_browser.rs`/`src/economy.rs` caches et extraire `core_config.rs` + `hud_parsers.rs`; laisser puzzles/room/hooks dans `lib.rs` tant que le profilage ne montre pas de gain de maintenance. Ne pas déplacer fonction par fonction avant un commit atomique compilable.

## Contradictions documentaires et plan d’alignement

| Documents | Contradiction / risque | Décision pour l’optimisation |
|---|---|---|
| `HANDOFF_CONTEXT.md:15-27` vs état actuel | Il décrit `src/lib.rs` à ~7 900 lignes, une ancienne passation du 15 décembre, 42 tests et un état Git ancien ; le fichier actuel fait environ 10 705 lignes, HEAD est `ba4b2be` et la baseline est 249 tests (248 passés + 1 ignoré). | Ne pas utiliser ses numéros de lignes ni sa baseline. Conserver ses avertissements historiques de non-régression, mais marquer toute preuve comme historique et vérifier le code actuel par symbole. |
| Ancienne version de `HANDOFF_CONTEXT.md` vs cible de la mission | Elle parlait d’une instance Prism/SkyBlock Enhanced comme source principale, alors que la mission cible l’instance Horizon `skyblock`. | Horizon et le dépôt sont la source d’exécution ; les JAR Prism étaient des références de comportement. |
| `HANDOFF_CONTEXT.md:24` vs code/mission | Il formule une règle absolue `Flow::Continue`, alors que le projet contient des interactions manuelles explicitement autorisées et des `Flow::Cancel` pour protéger/rendre les écrans. | Pour l’optimisation, ne pas introduire d’action automatique ni de nouveau paquet ; ne pas réécrire les interactions manuelles existantes sans test et demande explicite. |
| `PORT_MAP.md:31-38,151-155` vs baseline actuelle | Il revendique `tools/test_geometry.sh`, des builds natifs isolés et des nombres de tests historiques (128, etc.), alors que le fichier de géométrie est absent du checkout actuel et aucun build officiel n’a été lancé dans cette préparation. | Le tracker actuel fait foi : geometry « absent », tests actuels 248/0/1, build officiel à faire après code. Ne pas annoncer une validation actuelle à partir de PORT_MAP. |
| `PORT_MAP.md:125-155` vs demande actuelle | PORT_MAP documente déjà le writer asynchrone du cache marché et le fait que `item_browser` se réindexe sur `entries_revision`, mais ne documente pas le bug du garde `config.economy.enabled`/`item_list` dans `lib.rs:8958-8971`. | Préserver le writer/cache prix existant ; ajouter le correctif toggle et les tests dans le tracker courant, sans refaire un cache agressif de prix. |
| `PORT_MAP.md:442-562` vs code actuel | La description historique dit que l’Item List est déjà fonctionnelle et que les prix sont lus directement, mais elle ne garantit ni l’absence d’allocations par frame ni le comportement du toggle actuel. | Utiliser PORT_MAP comme contrat visuel/fonctionnel, pas comme preuve de performance ou de bug corrigé. |
| `NEXT_ROADMAP.md:3-29` vs mission actuelle | NEXT_ROADMAP priorise encore carte/splits/puzzles et demande de sauvegarder/rejouer toute son ancienne feuille de route ; cela contredit la priorité actuelle economy/item list et ferait perdre des tokens. | Ne pas exécuter la feuille de route historique dans cette reprise. La conserver pour son contexte, mais suivre S1–S7 de `HANDOFF_SOL.md`. |
| `NEXT_ROADMAP.md:33-37,72-81` vs garde-fou actuel | Il impose d’ajouter des toggles dans `data/skyblock_core/config.json` à chaque lot et d’activer des features principales, alors que cette phase interdit toute modification config et demande de préserver le rendu. | Aucun changement config dans S1–S5 sauf nécessité démontrée et autorisée par la mission ; documenter les clés existantes seulement. |
| `NEXT_ROADMAP.md:76-78` vs dépôt actuel | Il ordonne `bash tools/test_geometry.sh`, alors que ce chemin est absent ; il mêle aussi validations natives historiques à chaque étape. | Tester conditionnellement `[ -x tools/test_geometry.sh ]`; sinon noter « absent ». Réserver le build officiel à la validation finale ou à un lot nécessitant le prébuild. |
| `HANDOFF_CONTEXT.md`, `PORT_MAP.md`, `NEXT_ROADMAP.md` vs nouveaux handoffs | Aucun de ces documents ne demande explicitement de lire `HANDOFF_SOL.md`; leurs ordres de reprise sont donc ambigus après compaction. | `docs/HANDOFF_SOL.md` est le point d’entrée actuel ; `OPTIMIZATION_TRACKER.md:5` le rappelle explicitement. Les anciens documents ne doivent pas être supprimés car ils portent l’historique. |

### Alignement sans toucher au code

1. Garder `HANDOFF_SOL.md` comme source de procédure pour la mission optimisation.
2. Garder `OPTIMIZATION_TRACKER.md` comme source d’état, tests et commits ; le mettre à jour après chaque lot.
3. Ajouter dans une future mise à jour documentaire de `PORT_MAP.md` une note « état courant » renvoyant vers `HANDOFF_SOL.md`, sans réécrire les validations historiques.
4. Ne pas modifier `HANDOFF_CONTEXT.md` ni `NEXT_ROADMAP.md` pendant les lots Rust ; ils sont des archives de périmètres différents.
5. Après validation finale, faire un lot documentaire séparé qui recalcule les nombres de tests/builds et marque explicitement les sections historiques, sans supprimer les preuves d’anciens builds.

## Complément — autres optimisations `src/` avec correction ciblée

Ces points sont secondaires à S1–S4. Ils sont listés pour éviter que Sol perde du temps à refaire le grep global ; ne pas appliquer sans mesurer le chemin actif.

- **`src/dungeon_score.rs:122,537-692`** : `tick` nettoie/reconstruit `format!("{tab}\n{}", sidebar.join("\n"))`, et `render` crée `commands`/`paints`. Cause : parsing et buffers quand la sidebar n’a pas changé. Correction : stocker hash/texte de sidebar dans l’état, court-circuiter le parse si identique ; réutiliser seulement la structure de layout si score/rang/style/taille inchangés. Tests : même tab ne change pas l’état ni le compteur de parse ; changement de score invalide.
- **`src/skysoft_hud.rs:591-605,701-808`** : `resource_text` crée plusieurs Strings et `bars` fabrique des clés JSON (`format!("{name}Position")`, `Dimensions`, `TextPosition`) dans le rendu. Cause : configuration statique relue par widget à chaque frame. Correction : résoudre les chemins/positions dans `tick` ou dans un cache `HudConfigRevision`; garder les valeurs/texte de ressources dynamiques hors cache. Tests : positions importées identiques, nombre de widgets inchangé.
- **`src/skysoft_pet.rs:557-609`** : scan des slots 10..44 et parsing `petInfo` JSON lorsque l’état du pet n’a pas changé. Correction : clé d’invalidation `(LevelRef, slot identity, component hash, tab snapshot epoch)` ; ne pas cacher un pet après changement de held item/XP. Tests : même stack réutilise le résultat, changement de `petInfo` invalide.
- **`src/chest_profit.rs:326-361`** : `render` reconstruit `items`/highlights et peut refaire les calculs de profit pour un menu inchangé. Correction : cache par `(MenuRef, slot snapshot revision, market.revision, Settings)` ; prix restent dans la clé `market.revision`, jamais TTL statique. Tests : changement de prix actualise le profit ; changement d’un slot invalide uniquement le coffre.
- **`src/valuation.rs:386-453`** : parsing de `petInfo` et nombreuses clés `format!` pendant l’estimation d’un stack. Correction : cache borné par empreinte des composants + `market.revision`, avec éviction et sans conserver de valeur si le prix est stale ; vérifier que `missing`/`partial` ne sont pas figés. Tests : même stack/marché stable ; prix changé recalculé.
- **`src/inventory.rs:427-545`** : rendu parcourt les paires et peut appeler `slot_boxes`, `slot`, lore/tooltip sur hover. Correction : cache des rectangles par `(MenuRef, size, panel)` et calcul des relations uniquement quand bindings/menu changent ; les tooltips restent hover-dynamiques. Tests : relation de slots et fermeture/menu nouveau.
- **`src/terminals.rs:289-382`** : `name.to_lowercase`, `tag_json(Tag::Compound(c.as_nbt().clone()))` et `items.clone` lors de la mise à jour des slots. Correction : normaliser le titre une fois par nouveau menu et comparer un snapshot de slot ; ne pas reparser un slot dont l’identité/composants n’ont pas changé. Tests : mêmes slots ne recréent pas les items ; nouvelle transition serveur est observée.
- **`src/party_finder.rs:563-590`** : drain de replies et création de `Vec` à chaque tick. Correction : `try_recv` directement dans une boucle avec petit buffer réutilisable dans l’état ; conserver bornes/expiration du worker. Tests : ordre, expiration, roster inchangé.
- **`src/chat_tabs.rs:535-591`** : largeur des labels recalculée par frame (`text_width`) et boutons parcourus. Correction : cache layout par `(channels, screen width, font/style revision)` ; mouse ne doit invalider que l’état hover. Tests : mêmes canaux/largeur même géométrie, canal ajouté recalcule.
- **`src/item_tooltips.rs:146-207`** : `custom_data(stack)` convertit NBT en `Value`; segments et `ch.to_string()` sont recréés. Correction : cache borné par identité de stack/composants pour `custom_data` et métriques, mais invalidation sur stack différent ; aucun cache de prix. Tests : tooltip de deux stacks différents ne partage pas les données.
- **`src/lib.rs:8873-8892`** : tooltip economy construit des lignes et clones settings à chaque hover. Correction : réutiliser la construction statique par `api_id`/composants, appeler `price_lines` avec market courant ; conserver stale et `missing` dynamiques.
- **`src/lib.rs:10288-10703`** : `Vec<WorldLine>`/`Vec<WorldQuad>` sans capacité explicite et nombreuses copies de snapshots. Correction : ajouter `with_capacity` mesuré ou buffers dans un `FrameScratch` local au State, remis à zéro chaque frame ; ne pas partager entre threads ni exposer une durée de vie invalide.
- **`src/lib.rs:7394-7465,7601-7648`** : diagnostics room construisent de longues `String` avec `format!` et parcourent des scans. Correction : garder toute production de debug derrière le mode/debug demandé, ne jamais générer ces chaînes dans le rendu normal ; tests vérifient que le diagnostic reste complet quand activé.
- **`src/lib.rs:299-300`** : `columns.clone()` dans la compression de carte. Correction : itérer par référence/`copied` si les colonnes ne sont pas consommées ; test pixels/runs inchangé.
- **`src/lib.rs:3302`** : `frames.clone()` avant déduction TTT. Correction : réorganiser la fonction pour emprunter ou consommer une fois, seulement si le compilateur et les tests prouvent l’équivalence ; priorité basse car ce n’est pas le rendu courant et le SDK peut laisser TTT en `InsufficientEvidence`.

## Passe Clippy lecture seule — 21-12-2026

Commande exécutée sans `--fix`, avec la cible hors dépôt :

```text
CARGO_TARGET_DIR="$SCRATCH/skycore-clippy-readonly" cargo clippy --all-targets --message-format=short
```

Résultat : compilation et Clippy terminés avec succès (`Finished dev profile`), 100 warnings pour la bibliothèque et 108 pour la cible de tests (95 doublons). Aucun fichier source, Cargo, configuration ou build du dépôt n’a été modifié. Les warnings non liés à performance, allocations, clonage ou taille de structure ne sont pas repris ici.

### Warnings retenus et impact

- **`src/chat_compaction.rs:274` — `extend` au lieu de `append`** : `remove.extend(entry.dividers.drain(..))` peut être remplacé conceptuellement par `remove.append(&mut entry.dividers)`. C’est un chemin de compactage de chat, pas un rendu par frame ; le bénéfice attendu est surtout de déplacer directement le contenu sans itérateur intermédiaire.
- **`src/lib.rs:3648-3649` — `contains_key` puis `insert`** : le BFS de déduction TTT fait deux recherches de table pour une nouvelle position. Utiliser l’API d’entrée (`entry`) supprimerait une recherche ; priorité secondaire, car ce n’est ni le tick Item List ni le rendu principal.
- **`src/skysoft_pet.rs:211-216` — enum `Observation` lourde** : Clippy mesure une variante minimale de 936 octets (`Present(Pet)`) et recommande de réduire l’écart de taille. `Box<Pet>` pourrait réduire les copies de l’enum mais ajouterait une allocation/indirection ; ne pas appliquer sans mesurer le chemin HUD et les transitions de `Missing`/`Empty`.
- **`src/bin_price.rs:23` — `as_bytes` après découpage** : `digits[first..].as_bytes()` est une micro-optimisation de tranche (`&digits.as_bytes()[first..]`), sans allocation supplémentaire. Impact négligeable et hors hot path d’écran.
- **`src/lib.rs:5678-5679` — clones pour construire une tranche de test** : Clippy propose `std::slice::from_ref(&room)`. C’est uniquement du code de test, sans impact runtime.

Clippy ne signale pas de clone évitable directement dans `src/mixins/`, `src/terminals.rs`, `src/inventory.rs`, `src/settings_paint.rs`, `src/settings_schema.rs`, `src/leap.rs`, `src/dragons.rs` ou `src/mask_hud.rs`. Les `.clone()` relevés ci-dessous ont été classés manuellement : certains transfèrent une propriété requise par l’API ou réalisent un clone-on-write.

## Audit ciblé des fichiers secondaires

### `src/mixins/`

- **`map_snapshot.rs:10-18,47-53`** : copie les couleurs de carte, dimensions et skins dans un snapshot possédé avant `observe_client_map`. C’est un hook de paquet/carte, pas une boucle de rendu ; les clones évitent d’emprunter l’état natif. Le coût peut être élevé pour une carte 128×128, mais il faut dédupliquer par `(level,map_id,patch)` seulement après mesure et sans supprimer l’application d’un patch.
- **`absorption_hud.rs:97-100`** : crée `rows` puis appelle `layout_into_with_heart_blink` uniquement lorsque l’absorption serveur diffère et qu’aucun autre HUD ne remplace le rendu. Allocation bornée par invocation HUD ; réutiliser un buffer n’est possible que si l’API accepte un buffer appartenant à l’appelant.
- **`detexturify.rs:124-152`** : `stack.clone()` à la ligne 137 est intentionnel et nécessaire au clone-on-write du renderer ; ne pas le supprimer ni muter l’item original.
- **`chat_compaction.rs:273-275`** : allocation du vecteur `remove` et drainage des diviseurs lors d’une fusion de lignes. Appliquer le warning Clippy `append` est le seul gain direct identifié dans les mixins ; ce hook est événementiel, pas par frame.
- **`settings_paint.rs:1-42`** et **`skysoft_hearts.rs:32-71`** : consomment un frame publié et reconstruisent les sorties natives pour le batch courant. Les `Vec`/clones servent à transférer les commandes et sprites ; cache seulement si le frame source est identique et que le batch/viewport le sont aussi.
- **`market_cache_writer.rs:57-67`** : clones de chemin, fichier et bytes nécessaires pour envoyer une tâche possédée au worker asynchrone ; ne pas remplacer par une référence au hook.
- **`lava_uploads.rs:22-110`** : transforme les meshes uniquement lorsque le remplacement lava/water est actif et que le mesh contient une couche concernée. `mem::take`, `resize`, `extend` et le double parcours sont liés au transfert de géométrie ; mesurer les uploads avant toute réutilisation de buffers.

### `src/terminals.rs`

- **`refresh:300-346`** est le coût principal : appelé par `render:456-466`, il parcourt les slots à chaque frame d’un terminal, appelle `display_name_plain`, clone le NBT des composants à `330-332`, puis reconstruit `items`.
- **`acknowledge:349-365`** refait des recherches de slots et crée `changed`; **`marks:368-390`** clone `self.items` pour appliquer la prédiction. Préserver la distinction état serveur/prédiction, mais indexer les slots et invalider sur snapshot de menu plutôt que par frame.
- **`render:467-518`** reconstruit `Grid` via `Grid::new:558-590` en GUI custom et relit `slot_boxes`/`slot_kinds` en GUI vanilla. Cacher uniquement les boîtes par `(TerminalKind, draw.size(), échelle/gap)` ; les marques, slots et labels restent dynamiques.
- Les `format!` de Rubix à `382-385` et `slot_text:534-545` sont limités aux états visibles. Aucun warning Clippy de clone évitable sur ce fichier ; priorité d’optimisation = snapshot slots, pas suppression aveugle de clones.

### `src/inventory.rs`

- **`render:427-464`** reconstruit le vecteur `slots` puis, en protection active, relit `slot_boxes` et chaque `menu.slot` pour tous les rectangles. Ce chemin est appelé depuis `screen_render_foreground:9009-9014`.
- **`render:470-488`** cherche les deux slots de chaque `Pair` par parcours linéaire ; un index `player slot -> Slot` construit avec le snapshot courant supprimerait ces recherches sans toucher aux interactions.
- **`render:491-528`** alloue seulement pendant un drag lorsqu’un tooltip est nécessaire ; ne pas le mettre en cache au-delà du `(source,target,bindings_revision)` car le hover et les messages changent.
- `self.pairs.clone()` à `inventory.rs:208` sert à comparer/éditer une copie avant sauvegarde ; aucune alerte Clippy performance. Mesurer d’abord le nombre de slots et de paires en écran réel.

### `src/settings_paint.rs` et `src/settings_schema.rs`

- **`settings_paint.rs:76-92`** publie un frame possédé et `Paint::new:102-109` commence avec `commands: Vec::new()`. **`outline:287-309`** et **`edge_normals:311-334`** allouent des vecteurs pour chaque forme ; le coût est limité à l’écran de configuration, mais un cache de géométrie par `(Rect,radii,border,scale)` serait possible si profilé.
- **`settings_paint.rs:143-163`** transforme le texte en une commande image par caractère. C’est volontaire pour la police Stella ; ne pas fusionner/cache sans préserver le clipping et les UV.
- **`settings_schema.rs:40-432`** construit toute l’arborescence des panneaux, mais l’appel est seulement `settings_ui.rs:162` dans `Screen::default`. Ce n’est donc pas un coût par frame ; ne pas introduire de singleton global pour ce petit catalogue statique.

### `src/leap.rs`

- **`assigned_names:103-116`** clone les noms et crée un roster pour l’assignation ; **`observe:128-162`** parcourt la tab list et normalise chaque ligne. Ces fonctions sont liées au menu/au tick de donjon, pas à chaque rendu Item List.
- **`targets:180-230`** inspecte les slots du menu, le nom et la lore des têtes lors de l’ouverture/usage du menu. `item_key_id(stack.item())` à `191` déclenche le warning de déréférencement identique à l’origine, mais aucun gain d’allocation significatif.
- `Role::parse:25-33` alloue via `to_ascii_lowercase`; cache uniquement si le même texte de tab est effectivement reparsé fréquemment.

### `src/dragons.rs`

- **`Tracker::scan:90-143`**, appelé au plus toutes les 100 ms par `lib.rs:9557-9564`, fait `entities_in`, lowercase du nom et recherche linéaire dans `self.dragons`. C’est un coût tick réel, mais la fréquence et la portée sont déjà bornées ; indexer par `entity.id()` serait la première optimisation sûre.
- **`active:145-153`** clone les dragons avant le rendu et **`render:185-229`** crée labels/`format!` par dragon. Le clone protège le verrou pendant les appels de dessin ; garder cette sécurité ou mesurer une itération sous verrou avant de la retirer.
- Clippy signale seulement trop d’arguments à `render:172-181` et un `if` collapsible à `212`; ce ne sont pas des warnings d’allocation. Ne pas transformer la signature sans type de contexte explicite.

### `src/mask_hud.rs`

- **`proc_kind:102-113`** compile sa regex dans un `OnceLock`, donc pas de compilation par message après le premier appel.
- **`chat:126-153`** ne lit la lore du masque que pour une activation Bonzo ; **`render:172-216`** cache déjà les trois icônes dans un `OnceLock`, mais crée le texte dynamique de `label:163-170` à chaque ligne. Ce texte dépend des ticks et ne doit pas être caché au-delà du tick courant.
- Les mutex de `scope:75-84`, `active:85-87` et `render:173-179` sont courts. Aucun clone évitable ou structure lourde signalé dans ce module ; priorité faible après Item List et terminaux.

## Corrections de références vérifiées

- Le hook courant est `impl Hooks for State` à `src/lib.rs:8189`, avec `screen_render_post:8910`, `client_tick_post:9460` et `render_level_stage:10255`; les anciennes mentions `SkyBlockCore` ou `8188` ont été corrigées dans les documents de reprise.
- `Browser::render` est bien à `src/item_browser.rs:292`, son garde interne est `305-307`, le vecteur `indices` est `317-323`, le label de page `353-359`, le tooltip `402-427`, et le scan d’inventaire `429-448`.
- `render_viewer` commence à `775`, prend le clone de `selected_entry` à `816`, filtre les recettes `875-885`, clippe les lignes `913-918`, et `recipe_ingredients` est `986-1029`.
- `Entry`/`searchable` sont bien à `src/economy.rs:150-162`; `price_lines` à `243-272`; `rebuild_entries` à `274-288`; `entry_from_json` à `614-637`; `api_id_json` à `670-704`; `icon` à `724-743`.
- La décision `item_list` de l’UI est bien `src/settings_schema.rs:285-289`; aucune référence ne doit prétendre que le toggle manque.
- `map_style::render_pixels_and_labels` commence à `353`, `map_style::overlays` à `491`, `dungeon_splits::layout` à `622`, et non aux anciennes bornes approximatives.
