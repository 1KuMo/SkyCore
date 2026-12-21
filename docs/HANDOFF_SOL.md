# HANDOFF_SOL — reprise autonome de l’optimisation SkyCore

> Archive du plan S1–S7, exécuté depuis. Les actions et références ci-dessous
> décrivent le plan d’origine ; consulter le [tracker](OPTIMIZATION_TRACKER.md)
> et l’[architecture actuelle](ARCHITECTURE.md) pour reprendre le projet.

## Top 5 actions immédiates dans l’ordre

1. Lire ce fichier, puis le tracker et l’audit ; vérifier `git status`.
2. Corriger le garde Item List dans `src/lib.rs:8958-8971` et ajouter la matrice de tests.
3. Lancer `cargo test`, mettre à jour le tracker, puis committer S1 seul.
4. Ensuite seulement traiter les caches statiques S2–S4 ; ne jamais cacher les prix.
5. Finir par `fmt`, tests, build officiel et `git diff --check` ; aucun push.

## 0 bis. Documentation publique et portabilité bouclées

La passe de publication documentaire a ajouté `README.md`, `docs/INSTALL.md`,
`docs/AGENT_SETUP.md`, `docs/WINDOWS_PORTABILITY.md` et
`docs/GITHUB_CHECKLIST.md`, et a renforcé `.gitignore`. Elle n'a modifié aucun
fichier Rust, `Cargo.toml`, configuration ou build. Les nouveaux documents
décrivent la commande native exacte :

```text
horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code
```

La documentation est maintenant considérée comme **bouclée** pour cette
mission : GPT-6.2 Sol ne doit pas refaire cet audit ni retoucher ces trois
guides sans nouvelle preuve ou demande explicite. `WINDOWS_PORTABILITY.md`
contient l'inventaire exact, les équivalents PowerShell et le plan de patch
P0/P1/P2 ; `INSTALL.md` contient les parcours Linux/Windows vérifiables et le
dépannage ; `AGENT_SETUP.md` contient le prompt autonome.

Cette commande est une référence de l'environnement Linux local, pas une
preuve d'exécution pendant la passe documentaire. Windows reste non validé ;
voir `docs/WINDOWS_PORTABILITY.md`. Les ajouts source-only documentés dans
`PORT_MAP.md`, notamment score/Slime/FPS et masks/buttons/party, ne doivent pas
être présentés comme des fonctionnalités garanties.

## 1. Ordre impératif de reprise

1. Se placer à la racine du dépôt.
2. Lire ce fichier, puis `docs/OPTIMIZATION_TRACKER.md`, puis uniquement les sections pertinentes de `docs/AUDIT_PREP.md`.
3. Exécuter `git status --short --branch` et `git branch --show-current`. Ne jamais réinitialiser, checkout, supprimer ou écraser les changements préexistants.
4. Reprendre à **Lot S1** ci-dessous, sans refaire l’audit général. Le bug exact est `src/lib.rs:8958-8971`, dans `State::screen_render_post` : l’appel `item_browser.render` est protégé par `economy.enabled` mais pas par `economy.browser` (`item_list`).
5. Pour chaque lot : modifier uniquement le lot courant, lancer `cargo test`, mettre à jour le tracker avec fichiers/tests/mesures/risques, puis créer un commit local atomique. Aucun `git push`.
6. À la fin seulement : `cargo fmt --check`, `cargo test`, lancer `tools/test_geometry.sh` uniquement s’il existe, puis le build officiel exact, nettoyer les timers autonomes si encore actifs, et laisser le résumé de test en jeu.

## 2. Objectif exact et contraintes

- Corriger `economy.item_list` pour qu’il soit désactivable indépendamment de `chest_profit`, `croesus_profit`, `npc_sell_price`, `bazaar_sell_price`, `bazaar_buy_price` et autres options d’économie. Le master `economy.enabled` ne doit être changé qu’après décision et tests explicites.
- Garder l’Item List activable sans chute FPS notable : cache statique catalogue/entrées normalisées/icônes/géométrie/index de recherche ; pagination/clipping visibles ; aucune allocation inutile par frame.
- Les prix sont volatils : ne jamais mettre Bazaar/Lowest BIN/NPC/average dans un cache agressif ou long. Une ligne de prix doit refléter la révision/précision courante et afficher stale quand nécessaire.
- Évaluer proprement l’affichage au survol du bord droit, sans casser la souris, les tooltips ou l’inventaire ; ne l’implémenter que si le comportement est clair et couvert.
- Préserver le rendu et les fonctionnalités existants des donjons, HUD, minimap, puzzles, terminaux, inventaire, mixins et economy. Assistance visuelle/passive : aucun clic automatique, mouvement forcé ou paquet serveur.
- Zéro bloat : ne créer un module ou cache que pour une responsabilité et un gain démontrables.
- Un lot = vérification = tracker à jour = commit atomique clair (`fix(...)`, `perf(...)`, `refactor(...)`). Zéro `git push`.
- Build officiel obligatoire avant conclusion :
  `horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code`

## 3. Chemins et état connu

- Dépôt : `skyblock-core-mod`
- Instance : `skyblock`
- Branche : `master`
- HEAD observé avant cette préparation : `ba4b2be feat: add passive dungeon boss overlays`
- Workspace déjà très modifié et non propre ; la liste exacte est dans la section « État Git exact » du tracker. Les documents de préparation puis de publication sont des changements documentaires distincts ; ne pas en déduire une autorisation de toucher au code.
- Baseline observée : `cargo test` = 248 passés, 0 échec, 1 ignoré ; `cargo fmt --check` = OK ; `tools/test_geometry.sh` existe dans le checkout actuel mais n’a pas été exécuté pendant cette passe documentaire ; warnings dead-code préexistants.
- Fichiers priorité 1 : `src/lib.rs`, `src/economy.rs`, `src/item_browser.rs`, `src/settings_schema.rs`, `src/item_tooltips.rs`, `src/valuation.rs`, `src/chest_profit.rs`.
- Audit exhaustif, causes, corrections proposées, tests et découpage : `docs/AUDIT_PREP.md`.
- Tracker de progression et reprise : `docs/OPTIMIZATION_TRACKER.md`.

## 4. Ordre exact des lots

### S1 — fix toggle, puis test et commit

Fichier/fonction : `src/lib.rs`, `State::screen_render_post`, lignes actuelles 8955-8977. Garder le rendu chest-profit sous son comportement actuel ; entourer uniquement `item_browser.render` d’un test `config.economy.browser` dans le garde economy existant. Vérifier aussi `screen_render_pre` lignes 8323-8331 pour fermer proprement un viewer si le toggle est désactivé.

Tests exacts : `Settings::load` avec `enabled=true,item_list=false,chest_profit=true`; matrice `enabled/item_list/chest_profit`; preuve que browser n’est pas rendu quand `item_list=false` et que chest profit continue. Voir `AUDIT_PREP.md`, section « Lot S1 » et « Tests unitaires exacts ».

### S2 — cache statique catalogue/recherche/icônes

Fichiers : `src/economy.rs:149-162,274-287,614-637,724-743`, `src/item_browser.rs:143-190,262-290`. Ajouter des champs normalisés à `Entry` ou un index statique, invalidé par `Market::entries_revision`; remplacer `Entry::searchable()` qui alloue par appel. Préserver le ranking, favoris, tags et vanilla. Ne pas cacher les prix.

Tests : recherche répétée réutilisée ; invalidations query/favori/catalogue séparées ; icon cache ; rareté identique. Voir les diffs conceptuels exacts dans `AUDIT_PREP.md` Lot S2.

### S3 — rendu visible sans allocations temporaires

Fichier : `src/item_browser.rs:292-448`. Remplacer le `Vec` `indices` des lignes 317-323 par une plage ; pré-calculer rareté et label de page ; séparer tooltip statique et prix dynamique ; éviter le scan/inventaire et lowercasing par frame. Ne pas altérer les rectangles 18 px, pagination ou couleurs.

Tests : exactement `columns × rows` slots visités ; dernière page bornée ; tooltip reflète le dernier prix ; highlight inventory invalidé sur query/menu.

### S4 — viewer recettes/fiches

Fichier : `src/item_browser.rs:775-969,986-1044`. Indexer recettes à l’update `Source::Recipes`, cacher la vue par entrée/tab/révision, garder clipping et liens. Les prix/coûts restent dynamiques. Tester patterns, pets, quantités, navigation et invalidation recipes.

### S5 — audit/perf global mesuré

Inspecter et traiter seulement les vrais coûts :
- `src/lib.rs:9460-9672` tick/map, `10255-10703` rendu monde ;
- `src/terminals.rs:456-545` ; `src/storage_viewer.rs:660-849` ;
- `src/skysoft_pet_render.rs:408-409` ; `src/item_tooltips.rs:160-207` ;
- `src/map_style.rs:496-595` ; `src/dungeon_splits.rs:629-727` ;
- `src/lib.rs:4823-4979` parsers zone/tab.

Chaque optimisation doit avoir une clé d’invalidation explicite et une mesure (allocations supprimées, appels/entrées visités ou timing interne), sans logs spam en production. Voir `AUDIT_PREP.md`, « Lot S5 ».

### S6 — découpage maintenable optionnel

Ne le faire que si S1-S5 sont stables. Ordre recommandé : `core_config.rs`, `hud_parsers.rs`, puis éventuellement `core_state.rs`, `map_pipeline.rs`, `room_pipeline.rs`, `puzzle_state.rs`, `hooks.rs`. Les plages actuelles et dépendances sont dans `AUDIT_PREP.md`, section « Découpage proposé ». L’alternative sûre est de laisser puzzles/rooms/hooks dans `lib.rs`.

### S7 — validation finale

- `cargo fmt --check`
- `cargo test`
- `tools/test_geometry.sh` si le fichier existe
- `horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code`
- `git diff --check`, `git status`, aucun push
- vérifier le retrait des timers de reprise de session, consigné dans le tracker.

## 5. Contrats de non-régression en jeu

1. Economy ON + Item List OFF : aucun panneau catalogue à droite ; chest profit/tooltip configurés restent disponibles.
2. Economy ON + Item List ON : catalogue, recherche, favoris, hover, pagination et viewer identiques visuellement.
3. Prix Bazaar/Lowest BIN changés : tooltip actualisé, aucun prix figé par cache statique.
4. Inventaire vanilla, coffre de donjon, auction/Bazaar, storage/Croesus : pas de clic intercepté par erreur.
5. FPS inventaire avec Item List OFF/ON comparés ; pas de régression de tooltips.
6. Donjons : minimap, doors, secrets, HUD, puzzles, terminals, star mobs, devices et overlays inchangés.
7. Aucun clic, mouvement ou paquet automatique introduit.

## 6. Documents historiques à traiter avec prudence

`docs/AUDIT_PREP.md` et ce fichier sont la source de vérité pour cette optimisation. `docs/OPTIMIZATION_TRACKER.md` est le journal mutable. `docs/PORT_MAP.md`, `docs/HANDOFF_CONTEXT.md` et `docs/NEXT_ROADMAP.md` contiennent des historiques de lots antérieurs, anciens numéros de lignes, anciennes baselines et parfois des validations dans d’autres workspaces ; voir la section contradictions ajoutée à `AUDIT_PREP.md` avant de réutiliser une affirmation.
