# Passation — Tic-Tac-Toe

Le solveur est actif dans `src/puzzle_tic_tac_toe.rs`. Le mixin passif
`src/mixins/tic_tac_toe.rs` observe les positions des cadres et le pixel
central (8256) des cartes reçues lors du rendu du scoreboard. Il fonctionne
avec le build officiel Horizon `7ec3f5b` sans appeler
`EntityRef::item_frame_map_id`, une API absente de ce prébuild.

Skyblocker place les cases en coordonnées relatives
`(8, 72 - ligne, 17 - colonne)`. Seules les cases jouées portent une carte :
114 indique X, 33 indique O. Un cadre du plateau dont la carte est illisible
ou inconnue, ou une case avec plusieurs cadres, invalide l’observation.
Une carte hors du plateau ne compte pas. L’observation doit être récente et
appartenir au monde courant. Le solveur rend au plus une boîte verte, au
tour de O et tant que la partie n’est pas terminée.

L’oracle Skyblocker archivé couvre 2 097 plateaux. Un ancien essai client et
serveur isolés a observé la boîte au centre après un X dans un coin, puis sa
disparition pendant le tour adverse. La validation Hypixel du build courant
reste à faire. Voir [preuves et provenance](PORT_MAP.md#tic-tac-toe--port-effectif-skyblocker-16-décembre)
et le [build de référence](OPTIMIZATION_TRACKER.md).

En jeu : vérifier le tag lancé, relever `tic_tac_toe_native` et
`tic_tac_toe_debug` avec `U`, puis vérifier la succession d’un coup X, de la
suggestion O et du retrait de la suggestion après le coup manuel.
