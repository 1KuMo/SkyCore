# SkyCore — tracker d’optimisation

## Validation de la branche Horizon 26.3

- La branche utilise Horizon natif `7ec3f5b`. Voir le
  [guide d’installation](INSTALL.md) pour Linux et Windows.
- Les corrections Slime, portes, libellés de carte et Custom Scoreboard
  passent la suite Linux (**324 réussis, 2 ignorés**), avec des régressions
  sur le relevé Slime à trois tuiles, l’ordre du scoreboard de donjon,
  l’horloge et les Bits. La session en cours utilise encore le build précédent.
- Le réglage d’avance de Goldor et le recalage au ping de réception de
  l’avertissement passent la même suite. Les anciens journaux donnent la
  cadence des impacts à la seconde ; le journal de phase par impact permet
  une mesure plus fine sur le prochain run, sans attendre la fin de Goldor.
- Le panneau Custom Scoreboard reprend les événements dans l’ordre du
  preset Prism, les monnaies par île, le format co-op et les seuils du
  carquois. Régressions sur les lignes et leur ordre : **326 tests réussis,
  2 ignorés**. Une comparaison graphique du même instantané entre le
  client Java et Horizon reste nécessaire pour conclure à l’identité.
- Sur Linux x86-64 : SDK, format, hygiène, géométrie et tests Cargo validés
  (**321 réussis, 2 ignorés**). Le build natif public
  `native-7ec3f5b-65d9773c6e62` a compilé avec le hook Arrow Align.
- Les tests couvrent notamment les rotations Arrow Align et leurs
  confirmations différées, les cycles Goldor et PY, le rappel Draft, la
  géométrie des portes, les rôles Spirit Leap et l’interpolation Blood Camp.
  Les 30 pads de Teleport Maze ont été comparés dans l’ordre au JAR Odin 0.3.6.
- Le premier impact de Goldor, le clic accroupi sur le dispositif terminé
  et le rendu des overlays restent à vérifier en partie. Windows et macOS
  n’ont pas été validés en client natif.

## Reprise de l’audit d’origine (historique)

- **Point d’entrée actuel** : ce tracker et son journal G1–G8. `docs/HANDOFF_SOL.md` et `docs/AUDIT_PREP.md` décrivent le plan Item List d’origine ; leurs numéros de ligne et leur ordre de reprise S1–S7 sont historiques.
- **État au démarrage de l’audit (21-12-2026 02:10 CET)** : branche `master`, HEAD `ba4b2be` (`feat: add passive dungeon boss overlays`). Le dépôt contenait déjà de nombreuses modifications et fichiers non suivis ; elles sont préexistantes et n’ont pas été écrasées. Aucun commit ni push n’a été effectué par cette préparation.
- **État Git après préparation Rust** : voir `git status --short --branch` ; les documents de préparation (`docs/AUDIT_PREP.md`, `docs/OPTIMIZATION_TRACKER.md`, `docs/HANDOFF_SOL.md`) ont été créés avant la passe de publication. Aucun fichier `src/`, `Cargo.toml`, configuration ou build n’a été modifié par ces passes documentaires.
- **État courant** : l’audit des 102 fichiers Rust hors `economy.rs`, les lots G1–G8, le découpage S6 et la passe inventaire (caches de présentation et profilage) sont terminés. Les lots de portabilité W1–W2 restent intégrés.
- **Prochaine action** : valider en jeu **`native-7ec3f5b-09d775d9229e`** sur `skyblock` avec la [checklist de validation](NEXT_ROADMAP.md), puis publier l’arbre assaini sur `origin/main` (push fast-forward autorisé, sans `--force`).
- **Validé** : `cargo fmt --check`, `cargo test` et `bash tools/test_geometry.sh` — **268 réussis, 0 échec, 2 ignorés** ; build natif officiel Linux réussi sur le checkout de travail. La validation en jeu et sous Windows reste distincte. Les chiffres 266/1 ci-dessous sont ceux du lot terminaux/boss avant la passe inventaire.
- **Timers de reprise** : `skycore-account-switch-*` et `skycore-resume-0545` absents des timers et unités utilisateur.

## Objectif et contraintes

Corriger le toggle `economy.item_list` indépendamment des autres options d’économie, puis réduire le coût de rendu de l’Item List sans modifier l’apparence ni la fonctionnalité. Préserver la fraîcheur des prix, ne pas introduire de bloat, traiter les vrais hot spots du dépôt, travailler par lots atomiques validés par `cargo test`, mettre à jour ce tracker avant chaque commit, ne jamais faire `git push`.

## Chantiers

### Extension — zoom des terminaux

- F8 → Dungeons → Terminals : `Custom Terminal Interface`, `Maximize Custom Terminals` et `Terminal Zoom Factor` (1–3×). La grille est centrée et limitée à la fenêtre ; les rectangles de clic proviennent des mêmes cases que le rendu. Le mode normal et le zoom désactivé conservent leur géométrie.
- Les bandes pleines au centre de chaque rectangle arrondi sont soumises d’un seul bloc, sans changer les angles ni créer de commandes intermédiaires.
- Test des six grilles et des clics au centre des cases et dans les marges : `cargo test --locked`, 263 réussis, aucun échec, 1 ignoré.

### Extension — HUD Thorn et Sadan

- F8 → Boss Overlays : `Thorn Mob Counter` (M4, F4 avec `Include F4`) et `Terracotta Timer` (F6/M6). Tous deux sont désactivés par défaut et indépendants des réglages des contours.
- Thorn lit l’anneau de l’arène à partir des positions vérifiées dans Odin 0.3.6 : 30 blocs M4, 25 F4. Les lanternes donnent les kills de la vague, et une lecture incomplète masque le compteur.
- Sadan réutilise les messages de phase des splits et lit la barre d’intérêt lorsqu’elle est reçue. Le temps restant est une estimation à partir de la barre lissée par le client (120 s à plein) ; en l’absence de cette donnée, le HUD indique le temps écoulé si le chat a fourni le départ.
- Les données sont échantillonnées toutes les 200 ms, sans scan d’entités ni construction de texte au rendu. Les états sont remis à zéro à la sortie, au changement de monde ou à une nouvelle entrée en donjon. Les ajouts n’envoient aucun paquet.
- Tests : géométrie des six terminaux, anneau incomplet, signaux Thorn/Sadan, suivi de la barre d’intérêt et fin de phase. `cargo test` et géométrie : 266 réussis, 0 échec, 1 ignoré. Une copie isolée de l’index a également compilé et passé ses 150 tests ; elle ne contient pas les ports préexistants encore dans le checkout.
- Build Horizon officiel avec le launcher `7ec3f5b` : `native-7ec3f5b-708fb47db5ae` installé et sélectionné sur `skyblock`, manifeste et `libskyblock_core.so` vérifiés, aucun mod omis. Les comparaisons en jeu sont dans [la checklist](NEXT_ROADMAP.md#nouveaux-hud-et-zoom-des-terminaux).

- [x] S1 — corriger le garde `economy.enabled` / `economy.item_list` et fermer la fiche ou les réglages à la désactivation.
- [x] S2 — index statique et cache d’icônes dans `src/item_browser.rs`, invalidés par le catalogue.
- [x] S3 — rendu paginé sans `Vec` d’indices par frame, prix à jour.
- [x] Seuil de révélation : écarté pour ce lot ; pas de changement de zone interactive sans validation ergonomique en jeu.
- [x] S2–S4 — réduire les allocations de recherche, rareté, tooltips et recettes.
- [x] S5 — examiner les ticks/rendus et retirer l’allocation de géométrie des terminaux.
- [x] S6 — rouvert à la demande : découpage de `src/lib.rs` en G1 et G7.
- [x] Tests ciblés Item List, économie et géométrie ; checklist de non-régression en jeu ci-dessous.
- [x] S7 — formatage, tests, géométrie et build natif officiel.

## Baseline

- Branche : `master`.
- HEAD : `ba4b2be feat: add passive dungeon boss overlays`.
- `cargo test` : succès, 248 passés, 0 échec, 1 ignoré ; 0 doctest.
- `cargo fmt --check` : succès.
- `tools/test_geometry.sh` : fichier absent.
- Warnings existants de compilation : dead code dans `src/lib.rs`, `src/storage_viewer.rs`, `src/public_item_data.rs` et quelques helpers ; aucun échec.
- Le workspace était déjà très modifié avant l’audit (`.gitignore`, `Cargo.lock`, `Cargo.toml`, assets/data/docs, `src/devices.rs`, `src/dungeon_splits.rs`, `src/economy.rs`, `src/leap.rs`, `src/lib.rs`, `src/map_style.rs`, mixins et nombreux fichiers non suivis). Ne pas réinitialiser ni écraser ces changements.

## Journal des lots

### G1 — structure de `src/lib.rs`

- Sortis du fichier racine : lecture/configuration (`config.rs`), solveurs (`dungeon_puzzles.rs`), parsing HUD/tab/chat (`hud_parsing.rs`), diagnostics (`dungeon_debug.rs`), orchestration des ticks (`client_tick.rs`), primitives de rendu du donjon (`dungeon_render.rs`) et fixtures (`odin_clay_tests.rs`).
- La macro `#[mod_api::horizon_mod]` reste sur l’implémentation racine : le launcher doit retrouver le point d’entrée `hooks()` à cet endroit. Les hooks délèguent le tick et le rendu monde sans changer leurs signatures.
- `cargo test --locked` sur le checkout : 254 réussis, aucun échec, 1 ignoré. Les parties modifiées avant ce lot ont été déplacées dans le checkout mais exclues du commit via une version du découpage construite depuis HEAD.

### G2 — scans de blocs et d’entités, carte et overlays

- `lib.rs` : une lecture d’état au lieu de deux pour les blocs à la fois hashés et journalisés ; le texte du hash est écrit dans le tampon de colonne et l’alias historique n’est recalculé que s’il diffère. Pour les mobs étoilés, collecte en une passe, deux candidats gardés sur la pile par classe de distance, pas de tri ni d’allocation par marqueur. Les seuils de refus d’une association ambiguë sont inchangés.
- `client_tick.rs` / `map_style.rs` : scan du repère d’entrée une fois par image reçue, contre un balayage de jusqu’à 16 384 pixels à chaque rendu de carte/Leap. Le repère physique reste relu dans son contexte courant ; suppression de la copie des pixels dans l’image de rendu.
- `dungeon_puzzles.rs` / `dungeon_render.rs` : Water Board ne copie plus l’état ni la liste des opérations en attente ; recherche bornée aux deux prochaines opérations et relâchement du verrou avant l’affichage. Les cinq lectures des blocs-repères restent fraîches. Les waypoints hors portée ne fabriquent plus de clé de masquage.
- `dragons.rs` : plus de collection de dragons actifs par rendu ni de `HashSet` éphémère au scan ; une lecture de la référence vivante par dragon.
- `cargo test --locked` : 254 réussis, aucun échec, 1 ignoré.

### G3 — snapshots de terminaux et parsing HUD/Leap

- `terminals.rs` : lecture de deux composants NBT empruntés au lieu d’une copie et conversion JSON de chaque stack. En l’absence de prédiction active, une seule résolution sur les slots autoritaires, sans copie du tableau. Rubix conserve sa cible issue du plateau autoritaire avant prédiction. Le test vérifie les enchantements et un override faux.
- `hud_parsing.rs` / `client_tick.rs` : le tick partage une seule vue ASCII minuscule entre clés, HUD et zone. Les chiffres sont empruntés, les quatre sous-scores s’additionnent sans collecte et les lignes du tab sont nettoyées directement dans le tampon final.
- `leap.rs` : examen du lore ligne par ligne sans concaténation ni copie minuscule ; priorité `dead` puis `offline`, sans modifier les cibles ou les requêtes manuelles.
- `cargo test --locked` : 254 réussis, aucun échec, 1 ignoré.

### G4 — boss, Blood Camp et devices

- `boss_overlays.rs` : le tick prépare les identifiants des bosses au lieu de rescanner toute la zone à chaque image. Le rendu revalide monde et nom, et lit position, boîte et santé en direct pour conserver le mouvement. Une nouvelle entité entre dans la liste au tick suivant.
- `blood_camp.rs` : les wireframes réutilisent les arêtes d’`add_box` sans allouer ni produire six faces ensuite jetées pour chaque boîte.
- `devices.rs` : Arrow Align indexe les frames en une passe dans un tableau fixe de 25 cases, refuse toujours les doublons et reconnaît le motif sans `Vec` de candidats. Simon vérifie l’identifiant du bloc pour le simple comptage ; les transitions qui ont besoin de `powered` continuent à lire l’état.
- `cargo test --locked` : 255 réussis, aucun échec, 1 ignoré.

### G5 — HUD expérimental, tooltips et peinture des réglages

- `dungeon_score.rs` : un sidebar identique rafraîchit sa date sans recopier ses lignes ; les entrées sont reparsées seulement si le tab, le contenu du sidebar ou le monde change. La péremption, l’horloge et le score continuent à être évalués au tick.
- `mask_hud.rs`, `skysoft_pet_render.rs` : un tampon texte réutilisé pour les trois timers ; le cooldown ne collecte plus le lore et l’animation du pet emprunte les durées des frames au lieu de créer un tableau temporaire.
- `item_tooltips.rs` : mesure d’un glyphe via un tampon UTF-8 sur la pile, sans allocation supplémentaire au-delà du `Text` affiché. `settings_paint.rs` : noms de sprites statiques, plus de copie de chaîne pour chaque glyphe ; l’oracle lit un `PathBuf` natif.
- Ces cinq fichiers étaient non suivis. Le lot les ajoute dans leur intégralité, avec leurs implémentations préexistantes, sans ajouter les autres fichiers du port.
- `cargo test --locked` sur le checkout : 255 réussis, aucun échec, 1 ignoré.

### G6 — observations natives, patches de carte et roster

- `mixins/map_snapshot.rs` / `lib.rs` : textures de profils empruntées, seules les chaînes modifiées sont conservées ; les patches de carte copient une tranche par ligne visible. Le test couvre une ligne partielle et le clipping des coordonnées négatives.
- `map_style.rs` : recherche des entités du roster en un parcours et consultation des textures du monde correspondant par identifiant, sans cloner la table complète.
- `mixins/splits_sidebar.rs` : pas de copie du nom de profil sur une observation identique. `mixins/blood_movement.rs` : les zombies hors portée sont écartés avant de lire les données de leur tête. Les filtres natifs et les observations de paquets restent passifs.
- `cargo test --locked` : 255 réussis, aucun échec, 1 ignoré ; l’application réelle des mixins reste au build natif final.

### G7 — frontières des salles et des solveurs

- `dungeon_rooms.rs` regroupe le chargement des salles, la reconnaissance de colonnes, les portes, la projection et la sélection de waypoints. `puzzle_tic_tac_toe.rs`, `puzzle_ice_fill.rs` et `puzzle_water_board.rs` séparent les trois grands solveurs ; `dungeon_puzzles.rs` conserve Blaze, Weirdos, Boulder, Beams, Quiz et Teleport Maze.
- `lib.rs` passe d’environ 10 700 à 3 340 lignes sur le checkout de travail. Aucun changement de tables, d’algorithme de puzzle ni de point d’entrée pour ce lot.
- `cargo test --locked` : 255 réussis, aucun échec, 1 ignoré ; le découpage a aussi été testé hors du checkout avec les seuls fichiers suivis préparés pour le commit.

### G8 — recherche des réglages et parcours Ice Fill

- `settings_schema.rs` / `settings_ui.rs` : un index statique des couples libellé/chemin, normalisation de la requête à la frappe et non lors du layout, du filtrage ou du dessin de chaque ligne. Le champ conserve sa casse et son curseur ; le test vérifie les zones interactives masquées.
- `puzzle_ice_fill.rs` : pas de tri des voisins à chaque nœud, même ordre gauche/droite/haut/bas entre cellules ouvertes. L’arrivée n’est visitée qu’au dernier pas possible ; la limite de nœuds reste en place et les dimensions sont vérifiées sans débordement.
- `cargo test --locked` : 255 réussis, aucun échec, 1 ignoré. Les deux fichiers de réglages étaient non suivis ; leurs implémentations préexistantes sont incluses avec l’optimisation.

### Couverture de l’audit global (chemins relatifs à `src/`)

Le relevé couvre chaque fichier Rust du checkout, y compris les helpers
injectés qui ne sont pas compilés par `cargo test`. Il distingue le travail
déjà éliminé des allocations nécessaires à une donnée fraîche ou à une API
qui prend possession de ses arguments. Les gains décrits sont des réductions
de travail vérifiables dans le code, pas des FPS mesurés en jeu.

| Domaine et fichiers | Décision |
| --- | --- |
| `lib.rs`, `client_tick.rs`, `config.rs`, `dungeon_rooms.rs`, `dungeon_debug.rs`, `odin_clay_tests.rs`, `visual_filters_tests.rs` | G1/G7 séparent les responsabilités ; G2/G3/G4/G6 réduisent le travail des entrées. Le diagnostic reste détaillé et hors rendu normal ; les numéros de ligne historiques sont à lire avec leurs symboles. |
| `dungeon_puzzles.rs`, `puzzle_ice_fill.rs`, `puzzle_tic_tac_toe.rs`, `puzzle_water_board.rs`, `dungeon_render.rs` | G2/G7/G8 : snapshots empruntés, opérations Water Board bornées, coûts de récursion réduits. Les axes, conditions de projection et lectures des gates restent inchangés. Les retries sur blocs/entités non chargés restent nécessaires. |
| `map_style.rs`, `leap.rs`, `leap_slots.rs`, `leap_ui.rs` | G2/G3/G6 pour calibration, roster, textures et lore. Assignations stables et clics manuels conservés ; l’UI Leap doit relire le menu et l’état des cibles, pas afficher un slot mis en cache et devenu invalide. |
| `boss_overlays.rs`, `blood_camp.rs`, `dragons.rs`, `devices.rs`, `dungeon_splits.rs`, `dungeon_score.rs`, `hud_parsing.rs`, `mask_hud.rs` | G2–G5 : scans et parsing regroupés, géométrie temporaire supprimée, formats d’horloge et mesures conservés. Les chiffres évolutifs restent calculés depuis l’horloge/le serveur. |
| `terminals.rs`, `inventory.rs`, `item_browser.rs`, `bindings.rs`, `protection.rs`, `inventory_buttons.rs` | S1–S5, R1 et G3 retirent les collections et décodages inutiles ; validation des slots, protections et routage des gestes restent sur le stack courant. Les écritures de réglages et listes de favoris sont déclenchées par l’utilisateur. |
| `item_tooltips.rs`, `tooltip_pan.rs`, `enchant_palette.rs`, `detexturify.rs`, `item_crash_cache.rs` | G5 supprime une allocation UTF-8 par glyphe d’enchantement. Le chroma continue à varier, le pan est numérique, la palette et les modèles sont déjà chargés paresseusement. Le cache de crash est borné et préserve le texte diagnostique. |
| `auction_clipboard.rs`, `bin_price.rs`, `valuation.rs`, `chest_profit.rs`, `croesus_overlay.rs`, `croesus_runs.rs`, `public_item_data.rs` | Gestes explicites ou données volatiles ; prix/coûts restent frais. Le coffre limite déjà les recalculs à 200 ms. Les contenus NBT publics sont bornés et les requêtes ne sont pas ajoutées au rendu. |
| `storage_pages.rs`, `storage_viewer.rs` | Les pages déjà observées et leurs stacks restent en cache ; hitbox, page active, contenu du slot et survol doivent suivre le client. Le clipping n’est pas changé sans comparaison graphique du scroll. |
| `settings_schema.rs`, `settings_ui.rs`, `settings_paint.rs`, `skysoft_layout.rs`, `skysoft_hud_draw.rs` | G5/G8 retirent les chaînes par glyphe et la recherche répétée. Les triangles, clips et poses de l’API transportent la géométrie courante ; pas de simplification visuelle des arrondis ou de l’anticrénelage. |
| `skysoft_hud.rs`, `skysoft_actionbar.rs`, `skysoft_pet.rs`, `skysoft_pet_render.rs`, `server_absorption.rs` | G5 : animation sans collecte intermédiaire. Les valeurs d’XP, du stack, de santé et d’absorption restent dynamiques ; conserver les snapshots bornés et les changements de contexte. |
| `chat_compaction.rs`, `chat_copy.rs`, `chat_motion.rs`, `chat_tabs.rs`, `chat_timestamp.rs` | Conservation de l’ordre, des styles et des événements de message. Le compactage traite les arrivées, la copie le geste et la mise en page ses lignes ; pas de cache commun qui confond styles, lignes repliées et canaux. W1 a séparé les API d’heure. |
| `class_ability.rs`, `player_outline.rs`, `menu_fps.rs`, `zoom.rs`, `lava_to_water.rs` | Petits modules de politique/état ; les calculs sont déjà bornés et les gardes restent sur leurs entrées. |
| `party_finder.rs`, `party_helper.rs` | Les réponses externes et actions optionnelles restent isolées du rendu ; pas de changement des requêtes, de leur fréquence ou de leur comportement. |
| `mixins/map_snapshot.rs`, `mixins/splits_sidebar.rs`, `mixins/blood_movement.rs`, `mixins/blood_clock.rs`, `mixins/device_active_name.rs`, `mixins/device_blocks.rs`, `mixins/tic_tac_toe.rs` | G6 : copies uniquement lors des changements de skins/profil, distance avant lecture NBT. Les autres sont des entrées bornées de paquet ou de rendu ; les transitions doivent rester ordonnées et fraîches. |
| `mixins/absorption_hud.rs`, `mixins/absorption_packet.rs`, `mixins/skysoft_hearts.rs`, `mixins/skysoft_snapshot.rs`, `mixins/class_ability.rs`, `mixins/completed_arrow.rs`, `mixins/protected_drop.rs` | Gardes de scope/gestes et sauvegarde des données natives inchangées. Éviter de partager un état de snapshot entre mondes ou menus. |
| `mixins/chat_compaction.rs`, `mixins/chat_copy_snapshot.rs`, `mixins/chat_input_frame.rs`, `mixins/chat_input_motion.rs`, `mixins/chat_motion.rs`, `mixins/chat_tab_click.rs`, `mixins/chat_tab_filter.rs`, `mixins/chat_tab_open.rs`, `mixins/chat_tab_outgoing.rs` | Ponts vers le flux natif ; certains transferts de `Text` sont des copies propriétaires exigées par Horizon. Ne pas mutualiser entre événements ou perdre la chronologie. |
| `mixins/detexturify.rs`, `mixins/hide_block_particles.rs`, `mixins/hide_falling_blocks.rs`, `mixins/item_crash_cache.rs`, `mixins/lava_refresh.rs`, `mixins/lava_uploads.rs`, `mixins/menu_fps.rs` | Filtres précoces ou traitement d’un upload, pas de nouveau scan de monde. Le copy-on-write protège l’état d’origine et la reconstruction des meshes reste nécessaire quand le pack change. |
| `mixins/settings_metrics.rs`, `mixins/settings_paint.rs`, `mixins/terminal_batch_scale.rs`, `mixins/terminal_scale.rs`, `mixins/terminal_survival_click.rs`, `mixins/market_cache_writer.rs` | Les helpers préservent clips, échelles et ordre de rendu ; pas de rétention des références natives entre frames. Seuls les caches jetables sont écrits hors du thread du jeu. |

`economy.rs` a été exclu de cette reprise. Les coûts encore dépendants de la
charge réelle (rendu des slots, mise en page des HUD, parsing lors d’un
changement de scoreboard, recherches de puzzles et consommation mémoire
des assets) se départagent avec des captures en jeu ; aucun gain FPS ni
équivalence graphique Windows n’est déduit de l’audit statique.

### W2 — chemins et outillage multiplateforme

- `tools/test_geometry.py` partage la résolution des chemins (`pathlib.Path`), l’option SDK, le lien symbolique Unix/la jonction Windows et les tests Cargo entre les deux lanceurs shell. Le runner refuse un lien vers un autre SDK et utilise `--locked` plutôt que de restaurer un snapshot de `Cargo.lock`.
- `tools/import_resourcepacks.py` écrit en UTF-8/LF, son test utilise le dossier temporaire système. Le test graphique de survie sort avec le code 77 hors Linux, avant de créer les données isolées. Les clés `ConfigPath` Rust restent des identifiants Horizon en `/` : elles ne représentent pas des chemins OS.
- `.gitattributes` fixe LF pour les fichiers texte concernés sans renormaliser le checkout. `WINDOWS_PORTABILITY.md` sépare l’inventaire historique des travaux encore à faire : tests de jonction/SDK/native TLS sous Windows, CI et éventuel adaptateur graphique.
- Linux : `cargo test --locked` et la géométrie passent (254 réussis, aucun échec, 1 ignoré), ainsi que le test Python des packs et un contrôle SDK avec espaces, réutilisation et refus d’un lien différent.
- `cargo fmt --check` et `git diff --check` passent. Le build Horizon officiel a produit et sélectionné `native-7ec3f5b-5d7b4e2c3447` pour `skyblock` ; manifeste et `libskyblock_core.so` vérifiés. Pas de test en jeu ni de validation Windows.

### W1 — heure locale du chat (Unix/Windows)

- `src/chat_timestamp.rs` : `localtime_r` reste sous `cfg(unix)` ; Windows utilise `libc::localtime_s` avec destination en premier et code de retour zéro. Les deux chemins partagent le formatage et propagent un échec sans lire le résultat.
- Le module préexistant était non suivi ; le commit inclut seulement ce module, sa déclaration et sa dépendance `libc` (déjà résolue dans le lockfile), sans embarquer le reste du port chat.
- `cargo test --locked` : 254 réussis, aucun échec, 1 ignoré sur Linux. Conversion testée avec un instant fixe, indépendamment du fuseau. Le code Windows et le build Horizon Windows n’ont pas été exécutés.

### R1 — rendu donjons, HUD, minimap, puzzles et inventaire

- `src/map_style.rs` : deux allocations et deux tris sur tas en moins par label ; bornes en une passe, tris de trois coordonnées sur la pile pour une salle en L. Le test fixe les positions et la troncature pour une salle simple, une salle en L dans deux orientations et une salle rectangulaire.
- `src/lib.rs` : suppression des clones de sept états de puzzles dans le rendu ; les gardes ne couvrent que la construction de primitives locales, sans appel au moteur. La comparaison normalisée des noms de salle ne crée plus deux chaînes. Les conditions d’affichage, primitives et lectures serveur sont inchangées.
- `src/dungeon_splits.rs` : largeur du titre mesurée une fois par construction du HUD. `src/inventory.rs` : pas de snapshot des slots pour les liaisons inactives ni de lecture de protection si la liste est vide ; le glyphe est mesuré au plus une fois par image.
- `cargo test --locked` : 253 réussis, aucun échec, 1 ignoré. Pas de mesure FPS en jeu lors de ce lot.

### S1 — toggle Item List

- `src/lib.rs`, `src/economy.rs`, `src/item_browser.rs` : le rendu Item List exige les deux toggles ; le profit conserve son garde et ses réglages propres. Le rendu pré-écran synchronise la visibilité et ferme le viewer désactivé.
- `cargo test --locked` : 250 réussis, aucun échec, 1 ignoré sur le checkout de travail. Matrice maître/Item List/profit et fermeture des réglages testées. Validation graphique différée à S7.

### S2 — catalogue, recherche, icônes

- `src/item_browser.rs` : nom et texte indexés par `entries_revision`. Les changements de requête ou de favoris ne reconstruisent pas l’index ; chaque recherche n’alloue plus de chaîne par entrée examinée. Les icônes (y compris les absences) sont mises en cache par catalogue, puis empruntées au rendu.
- `cargo test --locked` : 250 réussis, aucun échec, 1 ignoré. Le test recherche couvre la réutilisation, l’ordre des favoris et l’invalidation catalogue/icônes. Les prix continuent à être lus depuis le marché.

### S3 — rendu visible et données statiques

- `src/item_browser.rs` : parcours direct d’au plus `colonnes × lignes` résultats, sans collecte par frame. Couleur de rareté, statut du catalogue et libellé de page calculés à l’invalidation. Le tooltip réutilise le nom/lore du même objet ; prix, péremption et estimation sont recalculés.
- Le surlignage utilise la requête normalisée et conserve la lecture des stacks courants : pas de cache d’inventaire susceptible d’ignorer une mutation du serveur. Aucun changement de layout ni de survol.
- `cargo test --locked` : 251 réussis, aucun échec, 1 ignoré. Page complète/partielle et actualisation du prix avec le même tooltip couvertes.

### S4 — recettes, usages et fiches

- `src/economy.rs` / `src/item_browser.rs` : révision réservée aux recettes ; index construit à la première ouverture après actualisation, dans l’ordre du catalogue. Plus de parcours/parsing de toutes les recettes à chaque frame ni de recherche linéaire du catalogue pour chaque lien. Les étapes Kat, les quantités, le clipping et les liens gardent leurs données d’origine.
- La fiche Info emprunte le lore et ne dessine que les lignes dans le clip. Les prix et estimations restent dynamiques. Compromis : le premier affichage après actualisation fait le travail d’indexation.
- `cargo test --locked` : 252 réussis, aucun échec, 1 ignoré. Ordre, entrées/sorties, invalidation et tests existants des recettes couverts.

### S5 — audit des chemins chauds et géométrie des terminaux

- `src/terminals.rs` : une allocation temporaire de grille en moins par frame du GUI personnalisé, soit un `Vec` de 9 à 35 rectangles supprimé. Les mêmes rectangles, dans le même ordre, alimentent le tampon d’interaction réutilisé. Les indications et l’état des slots restent dynamiques.
- Carte et puzzles : fréquence existante de 300 ms pour la carte, cinq lectures fraîches maximum côté rendu du Water Board ; aucun nouveau délai ou cache d’état serveur. Storage, splits, HUD et tooltips : aucun changement sans mesure de coût et clé d’invalidation fiable ; les modules HUD/tooltip ajoutés avant cet audit sont de plus non suivis.
- `cargo test --locked` : 252 réussis, aucun échec, 1 ignoré ; géométrie Numbers/Melody vérifiée par le test existant.

### S6 — découpage optionnel

- Écarté pendant S1–S7, puis rouvert sur demande. G1 et G7 ont effectué le découpage en préservant les changements existants dans les fichiers d’arrivée.

### Stabilisation avant l’essai en jeu

- Tests de non-régression : parsing partagé et fraîcheur du score, Water Board,
  Ice Fill, doublons Tic-Tac-Toe, lore Leap, recherche F8 et Item List.
- L’extraction du filtre de lore Leap hors du code de test a nécessité le
  `native-build` officiel. Le tag `native-7ec3f5b-12838f3ca78b` avait remplacé
  `native-7ec3f5b-826e862a8bd9` ; le manifeste et la bibliothèque
  ont été vérifiés. Aucun résultat visuel ni Windows n’est déduit du build.
- La commande de référence est `horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code`
  avec le launcher épinglé, comme décrit dans [l’installation](INSTALL.md).
  Cette validation inclut les travaux préexistants du checkout.

### Validation historique G1–G8

- `cargo fmt --check`, `cargo test --locked`, `bash tools/test_geometry.sh` et `git diff --check` : OK sur le checkout de travail.
- Build officiel : `native-7ec3f5b-826e862a8bd9` était sélectionné pour `skyblock`. `native-mods.json` et `libskyblock_core.so` vérifiés, aucun mod omis.
- `src/lib.rs` : 3 335 lignes, contre environ 10 700 avant G1. L’audit de couverture ne laisse aucun fichier Rust hors économie non répertorié.
- Le build inclut les travaux préexistants encore présents dans le checkout. Aucun push ; aucun lancement de l’instance, mesure FPS ou test Windows.

### S7 — validation finale

- `cargo fmt --check`, `cargo test --locked` et `bash tools/test_geometry.sh` avec le SDK épinglé : OK. Tests Rust et géométrie : 252 réussis, aucun échec, 1 ignoré. `git diff --check` : OK.
- Le build officiel a produit `native-7ec3f5b-d591e4bcc87e`. `native-mods.json` et `libskyblock_core.so` vérifiés dans le dossier du tag.
- Les tests et le build portent sur le checkout de travail, avec ses changements préexistants. Les commits d’optimisation ne les embarquent pas. Aucun push.
- Les trois timers de reprise étaient absents ; le script résiduel `skycore-account-switch.sh` a été retiré sans simuler de touches.

#### Validation en jeu (à faire sur `skyblock`)

1. Lancer le tag exact et ouvrir F8. En inventaire, décocher Item List avec Economy et Chest Profit actifs : plus de catalogue, et le profit reste visible sur les bons coffres.
2. Réactiver Item List : recherche, favoris, page partielle, fiches, recettes/usages et retour dans l’inventaire. Contrôler que les prix suivent un rafraîchissement du marché.
3. Comparer les temps d’image d’inventaire dans la même scène, Item List OFF puis ON. Contrôler la minimap, le HUD, les terminaux et le survol des slots. Aucun FPS ni résultat Hypixel n’a été mesuré par S7.

### Lot P0 — préparation et cartographie (lecture seule)

- **Fichiers créés** : `docs/OPTIMIZATION_TRACKER.md`, `docs/AUDIT_PREP.md`, `docs/HANDOFF_SOL.md`.
- **Changements code** : aucun.
- **Mesures** : baseline ci-dessus. Les anciens timers de reprise de session
  ont depuis été retirés ; ils ne font pas partie du projet.

### État Git exact enregistré après la préparation

Commande : `git status --short --branch`

```
## master
 M .gitignore
 M Cargo.lock
 M Cargo.toml
 M assets/skyblock_core/lang/en_us.json
 M assets/skyblock_core/lang/fr_fr.json
 M data/skyblock_core/config.json
 M docs/PORT_MAP.md
 M horizon-mod.toml
 M src/devices.rs
 M src/dungeon_splits.rs
 M src/economy.rs
 M src/leap.rs
 M src/lib.rs
 M src/map_style.rs
 M src/mixins/blood_clock.rs
 M src/mixins/terminal_batch_scale.rs
 M tools/test_terminal_survival.py
?? assets/skyblock_core/textures/
?? data/skyblock_core/enchant_palette.tsv
?? data/skyblock_core/inventory_button_icons.json
?? data/skyblock_core/inventory_buttons.json
?? data/skyblock_core/skysoft_hud.json
?? data/skyblock_core/skysoft_pet_constants.json
?? data/skyblock_core/skysoft_pet_visuals.json
?? data/skyblock_core/stella_font.json
?? docs/AUDIT_PREP.md
?? docs/CLEAR_SCORE_SLIME_FPS.md
?? docs/INVENTORY_PERFORMANCE.md
?? docs/INVENTORY_VISUALS.md
?? docs/LEAP_OVERLAY.md
?? docs/OPTIMIZATION_TRACKER.md
?? docs/PARTY_MASKS_BUTTONS.md
?? docs/SCORE_AND_ARROW_GUARD.md
?? docs/SKYSOFT_PARITY.md
?? docs/STELLA_UI_PARITY.md
?? licenses/
?? src/auction_clipboard.rs
?? src/bin_price.rs
?? src/chat_compaction.rs
?? src/chat_copy.rs
?? src/chat_motion.rs
?? src/chat_tabs.rs
?? src/chat_timestamp.rs
?? src/croesus_overlay.rs
?? src/croesus_runs.rs
?? src/dungeon_score.rs
?? src/enchant_palette.rs
?? src/inventory_buttons.rs
?? src/item_crash_cache.rs
?? src/item_tooltips.rs
?? src/lava_to_water.rs
?? src/leap_slots.rs
?? src/leap_ui.rs
?? src/mask_hud.rs
?? src/menu_fps.rs
?? src/mixins/absorption_hud.rs
?? src/mixins/absorption_packet.rs
?? src/mixins/chat_compaction.rs
?? src/mixins/chat_copy_snapshot.rs
?? src/mixins/chat_input_frame.rs
?? src/mixins/chat_input_motion.rs
?? src/mixins/chat_motion.rs
?? src/mixins/chat_tab_click.rs
?? src/mixins/chat_tab_filter.rs
?? src/mixins/chat_tab_open.rs
?? src/mixins/chat_tab_outgoing.rs
?? src/mixins/completed_arrow.rs
?? src/mixins/item_crash_cache.rs
?? src/mixins/lava_refresh.rs
?? src/mixins/lava_uploads.rs
?? src/mixins/menu_fps.rs
?? src/mixins/settings_metrics.rs
?? src/mixins/settings_paint.rs
?? src/mixins/skysoft_hearts.rs
?? src/mixins/skysoft_snapshot.rs
?? src/party_finder.rs
?? src/party_helper.rs
?? src/player_outline.rs
?? src/public_item_data.rs
?? src/server_absorption.rs
?? src/settings_paint.rs
?? src/settings_schema.rs
?? src/settings_ui.rs
?? src/skysoft_actionbar.rs
?? src/skysoft_hud.rs
?? src/skysoft_hud_draw.rs
?? src/skysoft_layout.rs
?? src/skysoft_pet.rs
?? src/skysoft_pet_render.rs
?? src/storage_pages.rs
?? src/storage_viewer.rs
?? src/tooltip_pan.rs
?? src/zoom.rs
?? tools/SkysoftChatMotionOracle.java
?? tools/SkysoftChatTabsOracle.java
?? tools/StellaFontAtlas.java
?? tools/StellaShapeOracle.java
?? tools/import_enchant_palette.py
?? tools/import_inventory_buttons.py
?? tools/import_skysoft_hud.py
?? tools/import_skysoft_pet.py
?? tools/test_inventory_button_import.py
?? tools/test_skysoft_hud_import.py
?? tools/test_skysoft_pet_import.py
```

### État Git exact après ajout de HANDOFF_SOL

Commande : `git status --short --branch` (les autres lignes restent inchangées par rapport au bloc précédent)

```
## master
?? docs/AUDIT_PREP.md
?? docs/HANDOFF_SOL.md
?? docs/OPTIMIZATION_TRACKER.md
```

## Passe finale lecture seule — 21-12-2026

- `cargo clippy --all-targets --message-format=short` terminé sans erreur, sans `--fix`, avec un répertoire de build temporaire.
- Warnings performance/allocation/structure retenus et audit secondaire ajoutés à `docs/AUDIT_PREP.md` ; aucun `.rs`, `Cargo.toml`, configuration ou build du dépôt modifié.
- Références de lignes Item List, hooks, économie, terminaux, inventaire et fichiers secondaires contre-vérifiées contre le checkout actuel.
- `git diff --check` passe sur les trois documents de reprise.

## Passe documentation publique et portabilité — 21-12-2026

- Créés : `README.md`, `docs/INSTALL.md`, `docs/AGENT_SETUP.md`,
  `docs/WINDOWS_PORTABILITY.md` et `docs/GITHUB_CHECKLIST.md`.
- Mis à jour : `.gitignore`, ce tracker et `docs/HANDOFF_SOL.md`.
- Audit en lecture seule : les chemins locaux, Bash, les répertoires temporaires,
  `sway` et les opérations de symlink concernent les outils de test Linux ;
  aucun chemin personnel équivalent n’a été trouvé dans le runtime `src/`
  inspecté. Windows reste non validé.
- Cette passe documentait la commande native sans l’exécuter.
- Les statuts publics distinguent baseline historique, source expérimentale et
  travail incomplet. Aucun nouveau résultat de compilation, test natif,
  validation graphique ou test Hypixel n’est revendiqué.
- Périmètre respecté : uniquement Markdown, `.gitignore` et `README.md`
  modifiés ; aucun commit ni push effectué.

## Clôture documentaire Windows/Linux — 21-12-2026

Cette section clôt la mission documentaire demandée ; **GPT-6.2 Sol ne doit
pas refaire l’audit ni retoucher les trois guides** sauf nouvelle preuve
technique, changement de launcher/SDK ou demande explicite.

- `docs/WINDOWS_PORTABILITY.md` a été relu contre le checkout actuel et
  complété avec l’inventaire fichier/ligne/code/équivalent Windows/priorité/
  risque, les chemins Horizon `%APPDATA%`, les commandes PowerShell, les
  pièges MSVC/Rustup/CRLF/UTF-8/symlink et le plan de patch P0/P1/P2.
- `docs/INSTALL.md` sépare Linux et Windows, donne des commandes
  copier-coller, des critères de réussite par étape, douze erreurs/réparations
  exactes et un rollback sans suppression large.
- `docs/AGENT_SETUP.md` contient un bloc unique de prompt autonome avec
  détection OS/shell/outils, arbre de décision, contrôle de l’instance,
  clonage, build officiel, vérification de `native-mods.json`, règles de
  sécurité et format de rapport.
- Le seul script Bash du dépôt est `tools/test_geometry.sh`. Lors de cette
  passe, son équivalent PowerShell était spécifié mais `tools/test_geometry.ps1`
  n’existait pas encore ; il est présent depuis (runner Python partagé avec
  `--locked`), sans validation Windows exécutée.
- Audit source : `src/chat_timestamp.rs:47-62` reste le risque runtime P0
  (`localtime_r` POSIX). Les `ConfigPath` et les chemins `include_str!` sont
  des clés/chemins relatifs à conserver avec `/`, pas des chemins `%APPDATA%`
  à reconstruire dans le mod.
- Contrôles effectués sans build : liens Markdown internes vérifiés, absence
  d’espaces finaux vérifiée, changements limités à Markdown/README/
  `.gitignore`. Aucun `cargo`, build natif, modification Rust/config, commit
  ou push effectué.

## Passe inventaire : caches de présentation et profilage — 21-12-2026

- Commits locaux : `d83b7fd` (patchs de composants Detexturify réutilisés),
  `87988b6` (caches slots/prix/tooltips, profil optionnel) puis le commit du
  cache de conversion des stacks au dessin et de la documentation. Aucun push.
- Build installé et sélectionné : `native-7ec3f5b-09d775d9229e` ; `cargo fmt
  --check`, 268 tests réussis / 2 ignorés et `tools/test_geometry.sh` passent.
  L’index exporté seul compile et passe 152 tests / 1 ignoré, sans les ports
  non suivis.
- Banc headless (llvmpipe) `708fb47db5ae` → `153604753c29`, inventaire ouvert :
  CPU moyen 39,2 → 31,3 ms/image, passe HUD `render` 36,8 → 28,8 ms. Ces temps
  incluent le compositeur logiciel et le HUD ; ils ne représentent ni la RTX ni
  Hypixel et ne constituent pas une mesure de FPS.
- Profil `SKYCORE_INVENTORY_PROFILE=1` (µs/image, moyenne/max) : `pre` 2,0/6,6,
  `foreground` 99,9/157,5, `post` 230,0/1201,0, `slots` 97,4/152,4, `tooltip`
  0,2/0,5, `hud` 361,1/1188,5. Le banc n’ouvre pas le viewer Item List
  (`item_list = 0`) ; les passes imbriquées ne s’additionnent pas.
- Microbenchmark release des prix au survol : 0,971 → 0,026 µs/image.
- Conservés sans mesure : flou, HUD, terminaux, Leap et le viewer Item List.
  Le cache `item_stack` (512 entrées, clé d’identité de valeur) n’a pas été
  exercé par le banc ; il reste à confirmer en jeu.
- Limites : pas de FPS Hypixel/RTX, Windows non validé, checkout de travail
  avec ports non suivis. Le jeu personnel n’a pas été lancé.
