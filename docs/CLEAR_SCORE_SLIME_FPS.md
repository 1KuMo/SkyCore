# Score en clear, pivot Slime et FPS des menus — notes du lot initial

Pour les résultats postérieurs de compilation et de tests, voir le
[tracker](OPTIMIZATION_TRACKER.md).

## Frontière de validation

Ces trois ajustements sont dans les sources seulement. Aucun `cargo check`,
test Rust, build natif ni lancement de client n'a été effectué pour ce passage :
l'utilisateur joue et a demandé de différer les compilations. Le dernier build
utilisateur a échoué sur `head.lore(host)` dans `mask_hud.rs` ; le correctif
`.map(...)` n'a pas été recompilé. Les validations ci-dessous se limitent à
`rustfmt --check`, aux tests Python d'import et à la lecture statique du SDK.

## Score Skyblocker pendant le clear

- La sidebar est maintenant capturée sur `Game<'_>::tick` par le mixin
  `dungeon_splits_sidebar` (`sidebar_objective`, `list_scores`,
  `players_team`, `formatted_name`, lignes masquées `#` ignorées), puis
  transmise à `observe_dungeon_sidebar`. Elle n'est plus lue uniquement dans le
  dessin du scoreboard.
- `dungeon_score::tick` relit la sidebar tant qu'elle date de moins de 2 s et
  recalcule le score à chaque tick. Le score peut donc monter ou baisser
  pendant le clear, sans attendre un message de score final.
- `Inputs::read` aplatit le tab et la sidebar, retire les codes `§` via
  `clean_zone_text`, puis lit par regex les labels colorés ou espacés :
  `Completed Rooms`, `Secrets Found`, `Crypts`, `Deaths`, `Cleared` et
  `Time Elapsed`. Les lignes de puzzle `✖`/`✦` ajoutent toujours la pénalité.
- `Run::recover_clock` démarre le chronomètre depuis `Time Elapsed` uniquement
  si `Completed Rooms`, `Cleared` et `Secrets Found` sont présents et que la
  durée est valide. Le message exact de Mort reste la source normale.
- `Team Score: n (...)` reste prioritaire et fige le score final. Le diagnostic
  `live_dungeon_score:` est ajouté à `room_debug.log` ; il n'apparaissait pas
  encore dans le log de la partie en cours au moment de ce passage.

## Pivot de la salle Slime

- Le repère bleu (clay) donne `NE` (`rotation=1`), tandis que le coffre chargé
  de la variante observée donne `SW` (`rotation=3`, `1/1` contre `0/1`).
- `chest_pivot_from_blocks` teste les placements possibles et les quatre
  rotations à partir des blocs de coffre réellement chargés. Un gagnant unique
  avec au moins un coffre chargé est requis ; égalité, zéro coffre ou bloc non
  chargé → aucun pivot inventé.
- `refresh_slime_pivot` n'applique ce pivot vérifié que pour
  `room.name == "Slime"` et lorsqu'un point `CHEST` existe pour la salle. Le
  pivot vérifié est conservé si le coffre est déchargé ; `needs_tile_refresh`
  réessaie toutes les 400 ms tant que le pivot Slime ne vient pas des coffres.
- Aucune rotation globale n'est appliquée aux autres salles. Le test de rejeu
  U (`slime_loaded_chest_replay_selects_sw_instead_of_the_opposite_blue_corner`)
  attend `(rotation=3, origine -40/-104, 32×96)` pour le coffre local
  `(65,87,16)`. Les positions des secrets restent à confirmer en jeu.

## FPS dans les menus focalisés

- Nouvelle option `performance.uncapped_menus` (par défaut `true`) et entrée
  F8 **HUD & Layout → Uncapped Menus**.
- Le mixin HEAD annulable `focused_menu_fps` cible
  `horizon_client::game::options::Game<'_>::framerate_limit`. Il n'agit que si
  l'option est active, la fenêtre est focalisée, non minimisée et un écran est
  ouvert (`title` présent ou `screen != Playing` : inventaire, chat, pause,
  options, etc.). Il renvoie `260`, la valeur « illimité » de Horizon, au lieu
  du plafond `OutOfLevelMenu => 60` ou de l'option `max_fps` du joueur.
- Lorsque l'option est active, le retour illimité est direct : ni
  `battery_limit` ni `native_framerate_limit` ne peuvent réintroduire un
  plafond dans un menu focalisé. Le benchmark `graphics_tuning`, le jeu sans
  menu et les fenêtres non focalisées/minimisées gardent le chemin d'origine.
- Les 46 FPS rapportés dans l'inventaire ne démontrent pas un plafond :
  aucune valeur `T:` n'a été fournie. Le retrait des plafonds résiduels ne
  garantit pas de résoudre un coût de rendu. Ce changement n'est pas encore
  compilé ni vérifié en jeu.
- Le throttling d'inactivité/AFK de `framerate_limit` est contourné lorsqu'un
  menu focalisé est ouvert avec l'option active, puisque le mixin court-circuite
  la méthode d'origine. Le comportement AFK, batterie, benchmark et le clic hors
  menu restent à vérifier en jeu.

## Vérifications autorisées effectuées

- Inventory Buttons : dessin et clics (pression et relâchement) utilisent
  désormais le même filtre de titre pour exclure `Spirit Leap`, même avec
  l'overlay Leap désactivé. Les autres inventaires restent inchangés. Un test
  couvre le titre normal et coloré ; test Rust ajouté mais non exécuté.

- `rustfmt --edition 2024 --check` sur les fichiers concernés, dont
  `src/mixins/menu_fps.rs`, `src/menu_fps.rs`, `src/dungeon_score.rs`,
  `src/inventory_buttons.rs`, `src/settings_ui.rs`, `src/settings_schema.rs` et
  `src/mixins/splits_sidebar.rs`.
- `data/skyblock_core/config.json`, `inventory_buttons.json` et
  `inventory_button_icons.json` valides (`python3 -m json.tool`).
- 7 tests Python d'import passent (`PYTHONPATH=tools`).
- Aucun test Rust ni build natif exécuté.
