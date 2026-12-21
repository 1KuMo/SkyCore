# Passation technique

Le projet cible Minecraft 26.3 et le prébuild officiel Horizon `7ec3f5b`.
Le [tracker](OPTIMIZATION_TRACKER.md) donne le build actuellement validé et sa
portée. Voir aussi l’[installation](INSTALL.md), les
[modules](ARCHITECTURE.md) et la [carte des ports](PORT_MAP.md).

La passation du 15 décembre décrivait des problèmes de carte, de portes et de
puzzles avant les correctifs du 16 décembre. Elle ne décrit plus l’état du code :

- Carte et portes ont été essayées par le joueur sur un build antérieur.
  Les positions, la projection des salles et les secrets restent sensibles
  aux rotations et aux données disponibles.
- Tic-Tac-Toe lit les cartes reçues via un mixin natif passif. Voir la
  [passation de ce solveur](HANDOFF_TICTACTOE.md).
- Water Board utilise la conversion centre→coin et refuse les données
  insuffisantes ; le timing client est à vérifier en jeu.
- Ice Fill utilise les trois grilles fixes Skyblocker. Le tracé se limite aux
  segments rouges de chaque palier et disparaît si la solution est incomplète.
- Quiz utilise des positions coin-relatives indépendantes de l’animation
  des ArmorStands. Les positions et timings en jeu restent à vérifier.

Pour un diagnostic, vérifier d’abord la version réellement lancée dans le
relevé de lancement Horizon : le tag enregistré pour l’instance ne prouve
pas qu’un processus ouvert exécute ce build. Utiliser ensuite `U` dans la
salle et lire le `room_debug.log` actif dans les données du mod de cette
instance. Consigner le tag, la salle, la rotation, les observations
manquantes et l’état du solveur. Garder les journaux bruts hors de Git.
