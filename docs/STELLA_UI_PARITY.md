# F8 — port de l'interface Stella 1.0.7

## État au 19 décembre 2026

L'ancien écran est remplacé par le layout en colonnes du JAR installé
`stella-1.0.7+26.2.jar`. Ce n'est pas une sidebar inspirée de Stella.
**La parité visuelle complète n'est pas encore établie** : captures Horizon
inspectées, mais pas de paire de captures du client Stella dans le même état.
Le port complet de Skysoft reste distinct et incomplet :
[SKYSOFT_PARITY.md](SKYSOFT_PARITY.md).

### Implémenté

- Colonnes de 240 unités espacées de 260, titres et sous-catégories Stella.
- Échelle basée sur les pixels physiques, indépendante de l'échelle GUI.
- Police réelle Montserrat, atlas STB original (48, oversampling 2×2,
  padding 3, 2048²), SVG du JAR rasterisés avec JSVG 2.1.0.
- Meshes arrondis, bordures dégradées, frange AA d'un pixel physique,
  couleurs par sommet et clipping, sans remplacer cela par des rectangles
  Minecraft.
- Recherche, sections repliables, défilement par colonne, contrôles numériques
  et sliders. Clic gauche sur une section avec gate : activation ; clic droit :
  dépliage. Sections sans gate : dépliage au clic gauche.
- Éditeur de cinq HUDs existants : drag avec conservation de l'offset,
  molette d'échelle, snapping avec S, retour avec Échap.
- Sauvegardes au changement/release, pas à chaque frame ; erreurs visibles,
  refus d'écraser un JSON illisible, conservation des champs inconnus.
- Publication de la configuration au tick suivant, sans redémarrage.
  Les snapshots en cours restent valides grâce à `Arc`.
- La touche d'ouverture suit son binding (F8 par défaut), fermeture comprise.

### Validation effectuée

- **168 tests Rust standard réussis, 1 oracle Stella ignoré**, **5 tests Python réussis**.
- Un test de parité supplémentaire, exécuté explicitement, passe contre
  les sorties du **JAR réel** : rayons clampés, contours, normales et
  interpolation des couleurs dans quatre cas, tolérance 0,0001.
  Il ne prouve pas l'identité de l'écran entier.
- Dernier build natif officiel réussi dans un launcher isolé :
  `native-7ec3f5b-923a6e28c4b4` (avec le mixin de compactage chat).
- Parcours client/serveur réel, Survival, instance jetable :
  en environnement isolé pour la dernière passe
  `--settings` (chat compacté et divider blocks compris) ;
  également pour la passe F8 initiale.
  Toggles sauvegardés, recherche Melody, saisie entière 4, slider vers 6,
  drag de carte, échelle molette 1,4 → 1,5, fermeture/réouverture.
  Les protections de terminaux existantes passent aussi : aucun clic
  automatique, mauvais clic bloqué, clic manuel attendu transmis.
- Captures inspectées : `settings-collapsed.png`, `settings-expanded.png`,
  `settings-search.png`, `settings-number.png`, `settings-hud-moved.png`,
  `settings-reopened.png`, `settings-chat-count.png`.

Le contrôleur épinglé ne sait pas synthétiser F8 : **seulement dans la fixture**,
le binding settings est réassigné à F6. Le défaut livré reste F8.
L'instance personnelle et ses bindings ne sont pas modifiés.

### Rejouer

```sh
cargo test --lib
python3 -m unittest discover -s tools -p 'test_skysoft_hud_import.py'
python3 tools/test_terminal_survival.py \
  --build /CHEMIN/DU/BUILD \
  --resources /CHEMIN/DES/RESSOURCES/26.3 \
  --world /CHEMIN/DUNE/COPIE/DE/FIXTURE \
  --settings
```

Oracle indépendant (classpath comprenant Stella, le client Minecraft 26.2,
Kotlin, JOML et leurs dépendances ; aucune classe Mojang copiée dans le dépôt) :

```sh
oracle_dir="$(mktemp -d)"
java --class-path "$STELLA_ORACLE_CLASSPATH" tools/StellaShapeOracle.java \
  > "$oracle_dir/shape-oracle.json"
STELLA_SHAPE_ORACLE="$oracle_dir/shape-oracle.json" \
  cargo test --lib geometry_matches_installed_stella_jar -- --ignored
```

### Limites restant à traiter

- Comparaison visuelle complète avec le client Stella ; animations des toggles
  et transitions de sections non reproduites intégralement.
- L'éditeur utilise encore des enveloppes de prévisualisation fixes pour
  certains HUDs à contenu variable, pas leurs dimensions mesurées à chaque frame.
  Il n'expose pas encore tous les réglages non booléens du fichier.
- Le **compactage chat** est désormais porté et validé visuellement, avec
  retrait de la ligne précédente dans l'historique, suffixe gris `(N)` sans `x`,
  conservation des styles/événements/signatures et divider blocks SkySoft.
  Les limites « plus de 5 messages intermédiaires / plus de 60 secondes », les
  collisions de style et les blocs de dividers sont couverts par les tests et
  le parcours `--settings` (détails dans
  [SKYSOFT_PARITY.md](SKYSOFT_PARITY.md)). La comparaison pixel à pixel avec
  le client Java reste à faire.

Licences et adaptations : `licenses/stella/NOTICE.md`.
