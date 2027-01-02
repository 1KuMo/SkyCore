# Port map

## Branche Horizon 26.3

Cette branche reprend les fonctionnalités SkyCore publiées après la migration
en gardant le moteur et le protocole natifs de Horizon 26.3. Le HUD Prism lit
le scoreboard et les skins Tab déjà disponibles côté client ; Bigger Heads
redimensionne le modèle GUI après son rendu par Horizon 26.3.

Le port conserve aussi Spirit Leap, Croesus, les alertes 270/300, les sons et
timers de masques, la porte Fairy rose et les solveurs de puzzles. Les tables
de salles embarquées servent de repli quand les données du client manquent.
Voir le [tracker](OPTIMIZATION_TRACKER.md#validation-de-la-branche-horizon-263)
pour la validation de ce build et le [guide](INSTALL.md) pour le lancer.

**F8 → Boss Overlays** : Goldor Tick (60 ticks) et Storm PY (70 ticks à
partir de la première des deux annonces de Storm : 55 d’Odin 0.3.6 + 15) sont activés
par défaut. Goldor Start (64 ticks), Storm Pad, Lightning (520 ticks),
Storm Ticks, Professor Fire Freeze et Server Lag sont optionnels. Chaque
compteur a son interrupteur et son bouton **Move / Resize** : déplacer
avec la souris et redimensionner à la molette. Les compteurs lisent les
répliques serveur avant les filtres de chat et avancent uniquement sur
les pings non nuls ; un nouveau monde les réinitialise. Le format par
défaut est en secondes, comme Odin ; les préférences existantes sont conservées.
Goldor démarre son cycle de 60 ticks dès « Who dares trespass into my
domain? », comme Odin, NoammAddons et NoFrills. **Goldor Tick → Advance Cue
(ticks)** avance le repère sans changer la cadence. Avec l’avance par
défaut de 3 ticks, les zéros arrivent à 57, 117, 177 et 237 pings non nuls
avant tout avertissement. L’ancien réglage `goldor_offset` n’est pas repris.
Après un avertissement de la barrière, le recalage utilise le ping courant
plutôt que le suivant. Les doublons rapprochés et les messages de masque
seuls ne décalent pas le cycle. Le journal relève l’écart de phase à chaque
impact confirmé ; les journaux antérieurs, à la seconde, ne suffisent pas
pour mesurer l’avance exacte nécessaire en jeu.

- **Portes du Blood Rush** : les passages verrouillés sont recherchés sur le
  périmètre de la salle actuelle, sur toutes ses tuiles reconnues ou sur la
  tuile du joueur tant que le reste est inconnu. La porte Fairy reste rose
  et disparaît à l’entrée dans Fairy. Les clés alimentent l’état rouge/vert.
- **Slime et carte** : le relevé `U` confirme les trois tuiles et la clay NE.
  Sans coffre concordant, le pivot des secrets de Slime est au coin opposé
  (SW dans ce relevé), comme le montrait un relevé antérieur avec coffre.
  Les noms et les compteurs de secrets sont ancrés aux tuiles de la carte ;
  le pivot des waypoints ne déplace pas ces libellés.
- **Spirit Leap** : les têtes du menu serveur restent utilisables même
  si le Tab n’a pas encore donné la classe locale ou le roster complet.
  Les classes connues restent sous les têtes si le menu serveur est conservé.
- **Teleport Maze** : le solveur Odin 0.3.6 utilise les 30 pads ordonnés,
  position et orientation des téléportations serveur, candidats et tracer.
  Les mêmes volumes d’intersection déterminent les pads visités et le
  classement du prochain pad. Les pads visités sont rouges et masqués
  par les murs ; les candidats vert/orange et le tracer restent visibles
  à travers les murs, comme dans Odin.
- **Blood Camp** : les distances et le timing d’Odin restent inchangés.
  Le point d’arrivée se fond sur 100 ms et un changement de prédiction
  repart de la position affichée, même si plusieurs paquets arrivent
  entre deux images.
- **Arrow Align** : sur le tableau 5×5 F7/M7, maintenir sa touche
  d’accroupissement laisse passer les clics manuels même après résolution.
  Après sept rotations depuis la position finale, le solveur réaffiche un
  clic restant dès réception de la rotation serveur. Debout, la protection
  tient toujours compte des clics en attente.

**F8 → Dungeons → Puzzle Solvers → Draft Reminder** reconnaît les deux
formats d’échec de NoammAddons, dont une mauvaise réponse à Oruo. Le rappel
local reste visible dans chaque onglet de chat. Seul un clic sur le bouton
envoie `/gfs ARCHITECT_FIRST_DRAFT 1` pour récupérer un Draft du Dungeon Sack.

**F8 → Boss Overlays → Livid Helper** reprend le solveur d’Odin 0.3.6 en
F5/M5 : la laine en `(5, 108, 43)` désigne le clone à encadrer. Les autres
clones ne reçoivent pas les boîtes génériques. Le compte à rebours
d’invulnérabilité de 340 ticks est optionnel et déplaçable.

Dans **Diagonal**, deux relevés de diagnostic retrouvaient bien les trois
tuiles, l’orientation et les secrets. Le masquage automatique ne traite
plus une lecture d’entités indisponible comme une disparition et distingue
les chauves-souris des objets au sol. `U` indique aussi combien de repères
de la salle sont déjà masqués.

L’[architecture](ARCHITECTURE.md) indique les modules actuels, et le
[tracker](OPTIMIZATION_TRACKER.md) donne le build et les résultats de validation
de référence. Les notes datées ci-dessous décrivent leurs propres snapshots :
« non compilé » dans un lot ancien ne décrit pas le build natif actuel.

## Croesus et Bigger Heads

**Dungeon Run Tracker 1.2.2 (Vyriv, MIT)** : adaptation native de
`DungeonEntrySignals`, `KuudraChatLines`, `RewardChatBlock`, des menus de
récompense et des cinq onglets. F8 → Dungeon Run Tracker et `/drt` ouvrent
`Overview`, `Loot`, `Runs`, `Overlay`, `Settings`. Les dimensions, la
navigation, les cartes, les colonnes de loot et les couleurs par défaut
reprennent les constantes de `DrtScreen` et `MainWindowLayout`. Le HUD et
son aperçu partagent le rendu des segments d'`OverlayLayouts`. Le suivi repose sur les
messages système, les emplacements du coffre et les prix SkyCore. L'historique
est conservé dans `skyblock_core/drt_history.json`. Le bouton Reset All du HUD
remet à zéro les compteurs de session sans effacer l'historique.
Dans `Overview`, `Metric` ouvre les cinq choix de DRT 1.2.2 : `Cumulative Profit`,
`Profit per Day`, `Runs Completed`, `Run Times` et `Profit per Run`.
Les quatre périodes restent sélectionnables même en mode compact. Le profit
par run requiert un lien confirmé entre le run et le coffre.
`/drt overlay` permet de régler la taille du HUD de 20 à 200 %.
`/drt croesus` affiche la dernière page reçue et les coffres du dernier run
consulté. Les aperçus Croesus ne sont pas ajoutés au loot confirmé.

Un aperçu ne produit pas d'entrée : le message serveur confirme l'ouverture.
Une ouverture historique via Croesus n'est pas rattachée arbitrairement au
dernier run du même étage. Les prix et coûts inconnus sont affichés comme
indisponibles. Le Fancy Menu remplace les aperçus Croesus reconnus par le
panneau centré de 236 pixels. Ses boutons renvoient uniquement le clic manuel
vers le bouton serveur vérifié ; sinon l'inventaire natif reste disponible.
Les thèmes personnalisés, la saisie manuelle Fabric, l'éditeur de texte
Custom et les services en ligne ne sont pas inclus. La géométrie de référence
est vérifiée hors jeu ; l'anticrénelage Horizon et les captures côte à côte
sur Hypixel ne sont pas validés pixel pour pixel.

- **Croesus — liste des runs** : états de SkyHanni 9.10.0 et de Skyblocker
  6.12.0-beta.3 dessinés sous les têtes, avec la coche Kismet par-dessus.
- **Catacombs — liste des coffres** : calcul et infobulles de profit, couleur
  verte pour le meilleur résultat et jaune pour le second s’il vaut deux
  clés. Les couleurs déjà vues restent attachées aux mêmes tiers de coffre
  quand on revient sur une run ouverte. Même sans historique, le coffre
  marqué déjà ouvert reste vert et le meilleur autre coffre passe en jaune
  s’il vaut deux clés ; s’il n’y a aucun indice de tier pour placer le
  coffre ouvert, SkyCore ne déduit pas le gagnant d’une liste réduite.
- **F8 → Inventory & Economy → Bigger Heads** : option SkySoft 0.1.33, réglable de
  50 à 200 % par pas de 5, avec le réglage de référence à 110 %. Seul le
  modèle de la tête change de taille ; le slot et sa zone de clic restent fixes.

Validation native Linux (`native-050b304-76e8f0e3a00a`) : page Croesus
simulée, coche Kismet, têtes au-dessus des fonds, même coffre vert après
ouverture, réglage F8 et estimation cohérente dans les deux vues. La parité
visuelle sur Hypixel reste à comparer en jeu.

## Autocomplétion et alertes de salles

- **F8 → Chat & Profiles → Command Autocomplete** : `/bz` et `/bazaar`
  complètent les produits du Bazaar ; `/ahs` et `/ahsearch` complètent
  les articles de l’hôtel des ventes. Dans `/ah`, choisir un article
  prépare `/ahs` dans le champ de chat, sans envoyer la commande. `/p`
  et `/pv` reprennent les joueurs visibles, les membres de la party
  et les amis déjà signalés par le serveur.
- **F8 → Dungeons → Room Clear Alerts** : `Room Cleared!` en blanc
  et `Room Complete!` en vert, d’après les changements de coche relevés
  dans la salle actuelle par l’analyse de salles. Si le compteur de
  secrets confirme la fin, le texte de la salle passe aussi au vert
  sur la carte.

| Puzzle | État actuel |
|---|---|
| Tic-Tac-Toe | Mixin passif actif, reconstruction depuis les cartes reçues et oracle Skyblocker. Essai isolé antérieur réussi ; validation Hypixel du build actuel à faire. |
| Water Board | Origine centre→coin corrigée, pattern/gates et ordre des leviers couverts hors jeu. L’assistant s’abstient sans lecture fiable ; timings à vérifier en jeu. |
| Ice Fill | Trois grilles fixes Skyblocker, reconnaissance corrigée pour le core avec barrière, tracés rouges indépendants. Tests de chemin et de géométrie ; confirmation en jeu à faire. |

## Revue des mises à jour — 27 décembre 2026

| Référence vérifiée | Impact sur les fonctionnalités portées |
|---|---|
| NoammAddons 1.3.8 | Table Quiz identique à la branche `data`. Les nouveaux modes Java d’affichage de la réponse sont différents du HUD natif. Score et alertes adaptés ; une question dans le chat sur le Mimic ne vaut pas une confirmation de mort. Le correctif d’auto-kick ne concerne pas le Party Finder passif. |
| Stella 1.0.8 | Mode Score avec bonus Chauve-souris et lecture des checkmarks de la carte. La migration du moteur graphique Java n’est pas nécessaire au F8 natif. |
| Skyblocker 6.12.0-beta.3 (26.2) | Le Quiz a déjà Golemforge, et les noms « Pipes » et « Pirate » sont déjà dans la base. Spirit Leap garde les positions fixes et rend la main au menu serveur si le remplacement ne peut pas fonctionner. |
| Odin 0.4.2 (0.3.6 dans l’instance 26.2) | Positions et couleurs Creeper Beams actualisées. Signature Ice Fill `-1936614296` ajoutée ; `1140917779` est partagé avec Withermancer dans Odin et reste ambigu pour Ice Fill. Les changements Java de GUI et de tick ne se transposent pas directement aux hooks Horizon. |
| SkyHanni 9.10.0 / SkySoft 0.1.33 | Les 155 seuils d’enchantement sont identiques au dernier `Enchants.json` public de SkyHanni. SkySoft 0.1.33 reste la version publique 26.2 de référence. |
| Detexturify 0.1.6 / Enhanced Storage 2.1.1 / SkyBlockPv 1.10.2 | Modèles explicites sur les têtes corrigés ; catalogue de 5 012 entrées identique. Les 33 ressources d’Enhanced Storage et les 47 de SkyBlockPv reprises sont identiques à celles des JARs récents. Les nouvelles options d’agencement et intégrations Fabric d’Enhanced Storage restent propres à ce mod. |

Revue des notes, des diffs pertinents et des données, sans compilation ni
essai Hypixel. Horizon reste épinglé à la révision du SDK du projet.

## Absorption Hyperion — état du lot initial

L'affichage des cœurs du HUD SkySoft conserve la dernière quantité
d'absorption reçue pour le joueur local, jusqu'à la prochaine mise à jour
serveur (dégâts, expiration ou nouveau bouclier). Il n'ajoute pas un délai
arbitraire de cinq secondes et ne modifie ni la santé ni les dégâts réels.
Le rendu et le placement des cœurs stabilisés utilisent la même quantité.
Sans métadonnée reçue, le rendu natif reste la référence ; un HUD entièrement
remplacé par un autre mod est respecté.

Le miroir est isolé par monde et identifiant d'entité, puis effacé à la mort,
au login/respawn et lors d'un tick sans monde. Trois tests Rust isolés passent
(persistance et consommation, invalidation de contexte, valeurs invalides).
Les trois mixins concernés passent l'application isolée sur une copie de
contrôle FNR avec le corps épinglé de `native_health_hud`. Pas de compilation
native ni de validation Hyperion en jeu. Publication différée à la demande
de l'utilisateur, pour grouper avec la prochaine fonctionnalité.

## Lava to Water — état du lot initial

F8 → Visuals → **Lava to Water** (`visuals.lava_to_water`, désactivé par défaut).
Les surfaces de lave des sections proches reprennent les sprites d'eau animés
du pack actif, sa teinte de biome et la couche translucide, sans pack additionnel.
Avec Defrosted actif, ce sont donc ses textures d'eau qui sont utilisées.
Le changement reconstruit les sections comme F3+A ; aucun état du monde,
dégât, collision, flux réel ou éclairage émis dans le monde n'est modifié.

Limites : conversion désactivée avec un pack de shaders ; terrain lointain
(LOD), brouillard et effets d'immersion de la lave non remplacés. Deux tests
Rust isolés passent (sprites/flags et teinte), mais ni compilation native ni
validation en jeu n'ont été effectuées. Après l'erreur `E_UNSUPPORTED_MACRO`
dans `present_chunks`, l'interception enveloppe son appel depuis `update_world`
(`WRAP_OPERATION`) au lieu d'instrumenter sa variable `uploads`. Les deux
mixins passent `horizon-mixins apply` sur une copie de contrôle du wrapper FNR,
avec le corps `update_world` de la révision épinglée ; ceci ne remplace pas
la compilation native complète.
Le libellé utilisateur F8 devient **SkyCore user** ; les crédits restent inchangés.

## Performances de l'inventaire — cache ciblé, à valider en jeu

La capture locale confirme un goulot CPU et non un plafond FPS :
`item_crash_details` représente environ 34,6 % des échantillons CPU principaux.
Le nouveau mixin `cached_item_crash_details` mémorise le texte des composants
inchangés sans retirer les détails des rapports de crash ni modifier le rendu.
Quatre tests isolés du cache passent ; le mixin est compilé dans le build natif
`native-7ec3f5b-09d775d9229e` et la passe complète (caches de présentation,
profil optionnel) est documentée dans le tracker et
[INVENTORY_PERFORMANCE.md](INVENTORY_PERFORMANCE.md). La confirmation visuelle
en jeu reste à faire.

## Score en clear, Slime et FPS menus — état du lot initial

Le score Skyblocker relit désormais la sidebar au tick client et non seulement
au dessin du scoreboard, tolère les labels colorés/espacés et récupère le
chronomètre depuis `Time Elapsed` lorsque les champs de progression sont
présents. Le pivot Slime est vérifié par coffre chargé pour la seule salle
Slime (`SW` au lieu du coin clay `NE`), sans rotation globale des autres
salles. Les menus focalisés (inventaire, chat, pause, options, écran-titre)
sont illimités (`260`) via `performance.uncapped_menus` et le mixin
`focused_menu_fps`, sans réappliquer les plafonds batterie/autres mods dans
ces menus. Les Inventory Buttons sont masqués et non cliquables dans Spirit
Leap. Détails, limites et
vérifications statiques : [CLEAR_SCORE_SLIME_FPS.md](CLEAR_SCORE_SLIME_FPS.md).
Aucune compilation, test Rust ou validation native pour ces ajustements.

## Leap Skyblocker et durée orange Phoenix — état du lot initial

Leap reprend les sprites, visages 2D et métriques du `LeapOverlay` Skyblocker
activé, avec la map au-dessus et clic manuel d'une tête vers le slot serveur
du joueur. Les classes gardent leurs positions fixes. Voir
[comportement et limites graphiques](LEAP_OVERLAY.md).

La durée orange Phoenix est réduite de 80 à 60 ticks à la demande de
l'utilisateur ; la recharge totale reste 60 secondes. Aucune compilation ou
validation native supplémentaire n'est revendiquée.

Protection Arrow Align renforcée pour les rafales : chaque clic manuel autorisé
est compté immédiatement avant la réponse serveur ; les confirmations de
rotation consomment ce compteur. Les clics excédentaires sont donc bloqués même
si l'écran n'a pas encore reçu zéro, sans verrou permanent après un clic de mate.

## Score Skyblocker et protection Arrow Align — état du lot initial

L'ancien panneau Dungeon HUD est remplacé par le score/rang dynamique de
Skyblocker et une ligne Crypts désactivable séparément. La protection des cadres
Arrow Align fonctionne aussi avant Goldor, bloque à zéro et se libère sur la
rotation reçue si un autre joueur dérègle la flèche. Aucun clic automatique.
Voir [comportement et validation différée](SCORE_AND_ARROW_GUARD.md) et
[provenance Skyblocker](../licenses/skyblocker/NOTICE.md).

## Fonds verts dans `/loadout` et `/pets`

- **SkyHanni 9.10.0** (`LoadoutSlotHighlight`) : fond vert `#55ff55`
  sous le loadout équipé de la page actuelle, avec les mêmes cases et
  exclusions pour les loadouts verrouillés, à configurer ou à équiper.
- **SkySoft 0.1.33** (`ActivePetHighlighter`) : fond translucide et contour
  verts sous le pet actif. Les vrais menus Pets, y compris les pages filtrées,
  utilisent le marqueur `petInfo.active` ou le texte `Click to despawn`.
  Le surlignage suit les mises à jour reçues, sans modifier les menus ni envoyer de clic.

Validation Linux isolée (`native-050b304-f5203ec63eba`) : fond sous le seul
loadout équipé, pet actif reconnu par le lore et par `petInfo` sur deux pages,
et contrôle sans surlignage dans un coffre ordinaire.

## Viseur, scoreboard et Tab du preset Prism

- **F8 → Visuals → EntityCrosshair** : dessin blanc courant de la version
  2.5.0, matrice 15×15 centrée à 80 %, identique sur les entités. Désactivé,
  Horizon rend le sprite du pack avec son pipeline normal.
- **F8 → HUD & Layout → Custom Scoreboard** : à droite, centré en hauteur,
  avec fond noir translucide arrondi et ombre de texte comme dans
  Custom Scoreboard 1.14.2. Les lignes visibles du scoreboard courant sont
  lues dans l’ordre serveur avant d’appliquer l’ordre des sections Prism.
  Les détails d’objectif et d’événement restent groupés et les lignes
  inconnues restent visibles. Le port reprend la date locale du lobby,
  l’heure SkyBlock à deux chiffres (lissée si l’horloge concorde avec le
  serveur), et regroupe clés, progression, coéquipiers et dragons en
  donjon. Les champs confirmés dans la section Info du Tab complètent
  l’île, le type de profil et la banque. Le maire, le ministre et leurs
  avantages viennent de l’API publique Hypixel ; la fin du mandat suit le
  calendrier SkyBlock (27 du troisième mois). La réserve de Bits est lue
  dans le menu Booster Cookie et diminue des gains observés dans ce monde.
  Le preset ordonne les événements par île et réintègre les widgets actifs
  du Tab, les monnaies attendues même à zéro, les banques co-op au format
  personnel/co-op et le carquois (couleurs par seuil et `∞` avec la
  Skeleton Master Chestplate). Les libellés, lignes de 9 px, marges de 5 px
  et coins de rayon 5 suivent la référence 1.14.2/Olympus. Hors SkyBlock,
  le panneau natif garde la main. Les actions Java et certaines données
  persistées côté SkyBlockAPI (dont les rotations de Jerry et le détail des
  bonbons de Spooky) restent hors du port. La comparaison pixel à pixel
  dans un même état de jeu reste à faire.
- **F8 → HUD & Layout → Skyblocker Custom Tab** : Tab vanilla par défaut ;
  maintenir **M** avec la touche de liste des joueurs ouvre la vue
  personnalisée, style Minimal centré à 91 %, avec cartes de zone et de
  donjon à partir du Tab reçu. Le raccourci est réglable dans les contrôles.
  Si les données ne permettent pas de construire les cartes, le Tab vanilla reste utilisable.

Validation Linux isolée : bascule du viseur et du scoreboard sans
redémarrage depuis F8. Les cartes de zone et de donjon sont couvertes par
des instantanés Tab de test ; le rendu sur Hypixel reste à vérifier.

### Donjons : repères et audio du preset

- **Stella 1.0.8** : secrets dessinés au trait de 3 px, couleurs du preset et
  libellés blancs au centre. Les routes restent désactivées. Les portes du
  blood rush utilisent le contour 3×3×4 et les couleurs rouge/vert selon
  la clé. Le repère de la Fairy Room vise le passage d'entrée, puis le
  rendu revient aux portes réelles de la salle une fois à l'intérieur.
  Les repères du rush s'arrêtent à l'ouverture de la Blood Door.
- **Audio** : les gains du profil Enhanced Sound Control sont appliqués aux
  sons vanilla correspondants. En donjon, les sons de mort des mobs sont
  coupés par identifiant, quelle que soit leur catégorie audio. Les procs
  Spirit, Bonzo et Phoenix utilisent le `note_block.pling` d'Odin ; le
  volume de l'interface doit être audible pour l'entendre.
- **F8 → Visuals → Mute Duplex Shot Sound** : filtre local actif par défaut
  sur SkyBlock, quel que soit l'objet tenu.
  Les tirs mesurés sur Hypixel émettent un son aigu sur `Neutral`, puis
  deux copies graves de `minecraft:entity.arrow.shoot` sur `Master`
  (hauteur 0,6984127, volume 0,5). Le filtre cible cette signature au
  démarrage de la lecture audio, quelle que soit sa position, sans
  dépendre de l'ordre ou du délai des sons.
  Il ne modifie ni les flèches ni les dégâts.

## F8 Stella — 19 décembre

Écran en colonnes, renderer Lumina natif et police Montserrat du JAR.
Toggles, recherche, saisie/sliders numériques, déplacement et échelle des HUDs
testés dans un client isolé ; configuration appliquée sans redémarrage.
168 tests Rust, 5 Python et oracle géométrique du JAR réussis.
Le compactage chat SkySoft (retrait de la ligne précédente, compteur gris,
style/événements conservés, divider blocks) est validé dans le même parcours
`--settings` sur le build natif isolé `native-7ec3f5b-923a6e28c4b4`.
La comparaison visuelle complète avec le client Stella reste à faire.
État, preuves et commandes : [STELLA_UI_PARITY.md](STELLA_UI_PARITY.md).

## Skysoft personnel — audit et prototype HUD, 19 décembre

Voir `docs/SKYSOFT_PARITY.md` pour la référence 0.1.33, les 39 gates actifs,
les réglages exacts importés et le tableau des fonctionnalités restantes.
`src/skysoft_hud.rs` commence l'adaptation directe hotbar/armure/barres ;
`src/skysoft_pet.rs`/`src/skysoft_pet_render.rs` portent le pet ; le
compactage chat et les divider blocks sont portés dans `src/chat_compaction.rs`
et `src/mixins/chat_compaction.rs`.

Suite chat SkySoft : timestamps, copie souris/clavier, capacité d'historique et
animations verticales sont maintenant testés nativement ; preuves et limites
dans `docs/SKYSOFT_PARITY.md` (build `native-7ec3f5b-61e054e7fd8a`).
Les onglets ont ensuite été câblés (All/DM/Party, réponses sociales, sélection
souris/clavier) et validés sur les trois positions avec le build
`native-7ec3f5b-37790665ec4b` ; limites détaillées dans le document de parité.
La migration globale reste incomplète ; ne pas activer les HUD expérimentaux
sur cette seule validation chat.
**Port toujours incomplet et désactivé** par `skysoft_hud.json:enabled=false`
et `petEnabled=false` ; parité visuelle complète non démontrée. Les mixins
HUD, pet et chat compilent maintenant nativement dans un launcher isolé
(`native-7ec3f5b-923a6e28c4b4`). Ne pas qualifier ce travail de migration de
toutes les fonctionnalités.

## Freezes périodiques du cache marché — 19 décembre

Mesure sur la partie en cours, sans toucher au jeu : le thread principal écrit
exactement **684 032 octets toutes les ~20 s** (`market_bazaar.json`), puis
133 120 + 77 824 octets toutes les 120 s (`market_average`, `market_lowest_bins`).
Un échantillonnage de `/proc/<pid>/task/<tid>` a capté un blocage **D de 508 ms**
sur le thread de rendu, commençant exactement avec l'écriture de 684 032 octets.
La cause est `Host::data_files().write` : sérialisation JSON, contrôle de quota,
écriture et `sync_all`/fsync sur le thread du jeu.

Correctif :

- `src/mixins/market_cache_writer.rs` intercepte uniquement `write` pour les six
  caches jetables `skyblock_core/market_*.json` du mod (`bazaar`, `lowest_bins`,
  `items`, `catalog`, `recipes`, `average`). Le fichier est copié dans une file
  bornée (8) et écrit par le thread `skycore-cache` via le même
  `write_for_with_quota` du moteur : mêmes quotas, verrou de stockage, contrôle
  de propriété et renommage atomique. Si le thread ne démarre pas, repli
  synchrone ; file pleine = cache perdu, jamais de blocage de frame.
- `economy.rs` sérialise déjà le document de cache sur le thread réseau
  (`Snapshot::prepare`) au lieu du thread de jeu.
- Les réglages utilisateur, records de splits, bindings et `room_debug.log`
  restent synchrones : seuls les snapshots de marché sont différés.
- `item_browser` se réindexe sur `entries_revision` (catalogue/variantes) et
  plus sur chaque variation de prix ; les prix restent lus en direct.

Validation : **128 tests Rust** (`price_refresh_does_not_force_item_browser_reindex`,
`only_disposable_market_snapshots_use_the_async_cache_writer`,
`snapshot_serializes_the_cache_on_the_fetch_worker`), formatage et
`git diff --check`. Build natif isolé **`native-7ec3f5b-a7afcba090b0`** compilé
et sélectionné ; le test de survie terminal reste indépendant.

## Blood Camp Odin, Mage Beam et capacité Noamm — 19 décembre

Références relues dans les JARs installés : Odin **0.3.6**, Noamm
**1.3.7-26.2-legit**. Configuration personnelle confirmée :
Blood Camp Odin activé (Noamm désactivé), capacité Noamm normale sur **V**
(`key=86`), ultime non bindé.

- `src/blood_camp.rs` reprend les 9 textures de Watcher et 23 textures de
  têtes de mobs autorisées. Le mixin de mouvement lit les **cibles reçues**,
  avant interpolation, uniquement pour une armor stand autorisée à ≤20 blocs
  d'un zombie portant une tête de Watcher.
- Horloge fidèle au `ConnectionMixin` Odin : **50 ms par paquet Ping non nul**,
  pas un compteur de frames. Première vague 16,1 blocs / 3 900 ms ; suivantes
  11,9 blocs / 1 900 ms ; offset +40 ms, prédiction liée au ping, boîtes
  rouges/vertes puis aqua, ligne, compte à rebours. Pas de division par zéro
  sur plusieurs mouvements dans le même tick.
- Move HUD personnel `(256,176)`, échelle 2 ; annonces locales, titre
  **Kill Mobs** après 400 pings. Le compteur Watcher utilise `(8 + étage)`
  et son progrès reçu. Ce compteur est placé à droite de la barre native,
  plutôt que de réécrire son titre comme Java. Le lissage de la boîte de
  position utilise les dernières observations réseau, pas un objet Java.
  Nettoyage à la sortie du clear, changement de monde, retrait des stands.
  Aucun clic, visée, attaque ou message de groupe automatique.
- Mage Beam : son vrai type est **`minecraft:firework`**. L'ancien filtre
  `name.contains("fire")` le supprimait. Filtrage désormais explicite des
  seules flammes : le rayon blanc d'origine est visible, sans inventer de
  particules au clic ni modifier les attaques.
- `src/class_ability.rs` : un appui physique **V** en partie de donjon démarrée
  envoie le même `PlayerAction DROP_ALL_ITEMS` que
  `Noamm PlayerUtils.useDungeonClassAbility(false)` : action **4**, position
  zéro, direction **DOWN**. Pas l'ultime (action 5). Le chemin de drop/prédiction
  client n'est **jamais** appelé : protection et inventaire inchangés.
  Pas de répétition OS, pas dans les menus/spectateur ; requête à usage unique,
  même époque de monde, expiration 250 ms. Raccourci reconfigurable dans
  Contrôles ; option `class_ability.enabled`. Réglages visuels dans `blood_camp`.

Validation : **125 tests Rust**, formatage et diff check ; build natif isolé
**`native-7ec3f5b-40c2c6e1ced8`**. Essai distant survie en environnement isolé,
avec `tools/test_terminal_survival.py --dungeon-helpers` :
Deux appuis distincts → deux seuls paquets action 4 ; auto-repeat ignoré,
inventaire client identique, menu sans requête différée ; 20 firework créés
et zéro flame. Captures vérifiées : `blood-helper.png` (boîtes/ligne/temps)
et `blood-kill-title.png`. Le proxy **intercepte** les intentions de capacité
pour ne pas les exécuter comme de vrais drops sur le serveur vanilla de test.
Le test de clic de terminal survie reste passant. Aucun pilotage de la partie
Hypixel personnelle.

## Detexturify, packs et visibilité — 18 décembre

- `src/detexturify.rs` + mixin `resolve_item_uncached_into` restaurent les
  modèles visuels `hypixel_skyblock:*` connus : 5 012 entrées du référentiel
  Detexturify, états katanas/dagues/quiver, profils de têtes absents.
  La copie de rendu conserve les composants du véritable inventaire et les
  règles CIT des packs locaux. Le chemin non mis en cache est important :
  le GUI ne passe pas par `resolve_item_in_hand`.
- Les modèles inconnus gardent le pack serveur comme secours ; pas de faux
  accusés de téléchargement, ni de suppression des packs d'autres serveurs.
  La suppression du téléchargement/cache, les shaders et le style de tooltip
  complet du mod Java ne sont pas portés (voir `docs/DETEXTURIFY.md`).
- `extract_block_screen_effect` annule uniquement l'overlay Fire ; les dégâts,
  la durée du feu et la physique ne changent pas.
- Masquage des fragments locaux de casse/frappe (deux mixins, car ce chemin
  pousse directement les particules) et des particules block/item de cultures
  et de blocs reçues du serveur. Aucun objet ramassable n'est supprimé.
  Les critiques et les autres particules d'items restent visibles.
  Les particules d'un même sprite ne portent pas leur motif : manger une
  carotte peut donc aussi masquer les miettes de carotte.
- `tools/import_resourcepacks.py` a copié **25 packs** Java, octet pour octet,
  dans `~/.local/share/horizon/instances/skyblock/resourcepacks/`, sans écraser
  de fichier ni changer `options.txt`. Les formats dépendant d'un mod Java
  (notamment Catharsis) ne deviennent pas magiquement pris en charge.
- Pack local supplémentaire **SkyBlock Core - Lava to Water.zip** : sprites
  eau du pack Java sélectionné, animation/alpha conservés, teintés en bleu car
  la lave n'a pas le tint de biome de l'eau. Aucune modification du bloc, des
  dégâts, de la lumière ou de la physique. À activer au-dessus des autres packs
  dans le menu Packs de ressources ; la sélection personnelle n'a pas été changée.
- Réglages : `detexturify.enabled`, `keep_custom`, `replacements` et
  `render_filters.{fire_overlay,block_break_particles,crop_drop_particles,block_drop_particles}`.
  `true` signifie masquer pour les filtres. Rebuild puis redémarrage du jeu
  nécessaires pour charger le nouveau code.

Validation : **120 tests Rust**, test Python d'import (archives/images réelles,
idempotence, conservation des originaux/options, refus d'écrasement),
`tools/test_geometry.sh`. Build natif isolé :
**`native-7ec3f5b-0afda7ca925f`**.
Test survie distant `--visuals` réussi sous
un environnement isolé :
Hyperion Hypixel identique pixel par pixel à l'épée de fer vanilla ;
20 particules de critique visibles, zéro block/item de récolte créé ;
clic Numbers réel conservé (`slot=11`, `button=2`, `kind=3`).
La partie Hypixel personnelle n'a pas été pilotée ni interrompue.
Essai supplémentaire avec le pack généré chargé :
un environnement isolé ; lave affichée bleue avec texture
d'eau, puis joueur réellement en feu (`Fire=161` ticks d'après le serveur),
capture `burning-no-overlay.png` sans overlay. Le test de lave et tous les
tests précédents passent dans ce même essai. Les processus isolés sont arrêtés.

## Correctif clics de terminaux en survie — 18 décembre

Retour Hypixel : rendu correct, clics sans effet. Cause identifiée dans le SDK
épinglé : `native_menu_refs::client_click_ops` refuse `MenuClick::Clone` lorsque
`creative == false`, avant toute prédiction ou émission. Odin utilise pourtant
ce bouton milieu / CLONE pour les terminaux en survie. Les essais précédents
en créatif ne couvraient pas ce refus.

- `src/mixins/terminal_survival_click.rs` conserve le clic Odin en passant par
  les validations existantes du menu et du slot. Seule la classification
  creative-only du wrapper est levée ; le mode réel du joueur et la prédiction
  survie restent inchangés.
- Permission thread-local à usage unique, pour **un slot précis**, active
  uniquement pendant la soumission d'un geste manuel validé par le solver.
  Aucun clone général en survie, aucune modification du moteur de référence,
  aucun changement au clic droit Rubix ou aux autres fonctions d'inventaire.
- Un refus de `menu.click` est désormais journalisé et annule la prédiction
  visuelle restante au lieu d'être ignoré. Aucun retry automatique.
- Test de régression de la permission : mauvais slot, consommation unique,
  absence hors du geste et nettoyage même sur panic.
- `tools/test_terminal_survival.py` permet de vérifier le paquet réel depuis
  un client **survie**, serveur et compositeur headless isolés. Il copie le monde
  de fixture fourni, ne lit aucun compte et ne touche pas à la session active.
  Arguments : `--build <build-natif> --resources <ressources-préparées>
  --world <monde-de-fixture>`.

Validation : **116 tests** Rust, `tools/test_geometry.sh`, formatage et
`git diff --check` réussis. Build natif isolé du correctif :
**`native-7ec3f5b-17f2704f8703`**.
Essai distant survie réussi sur une instance isolée :
clic Numbers valide reçu par le proxy avec `slot=11`, `button=2`,
`input=3 (CLONE)` ; clic hors ordre bloqué ; aucun clic automatique.
L'instance Hypixel de l'utilisateur n'a pas été pilotée ni arrêtée.
Même test sur l'ancien build `43a21f1e705f` : zéro paquet pour le clic valide,
reproduisant le bug sur cette version.
Tous les processus des nouveaux essais ont été arrêtés.

## Fidélité visuelle des terminaux/devices Odin — 17 décembre

Nouvel audit direct du JAR **Odin 0.3.6 installé**, y compris les callbacks
`TerminalSolver$1..7`, `SimonSays$1..6`, `ArrowAlign$1..3`,
`ArrowsDevice$1..5`, `termGUI/{TermGui,CustomTermGuiKt,MelodyGui}` et
`RenderUtilsKt`. Le fichier utilisateur actuel active Terminal Solver avec
**Render type = ODIN**, et non CUSTOM_GUI. Cette section remplace le périmètre
visuel limité documenté le 16 décembre ci-dessous.

- Mode **ODIN** par défaut : fond `#1A1A1A`, objets du terminal masqués,
  solutions pleines de 16×16, textes blancs centrés ; plus de contours génériques.
  Inventaire et cadre vanilla restent présents comme dans ce mode d'Odin.
- Mode **CUSTOM_GUI** disponible dans `terminals.render_type` : grilles exactes
  2×5 Numbers, 3×5 Panes, 3×3 Rubix, 4×7 Select, 3×7 Starts With,
  5×7 Melody ; slots 24 px, gap 2, padding 2, centrage et arrondi 5,
  scale 2 / Melody 1.5. Pas de titre ou d'icône ajouté.
- `src/mixins/terminal_{scale,hud_scale}.rs` applique temporairement l'échelle
  normale 3 aux métriques GUI et au batch rendu. Aucun changement de
  `options.txt`, des préférences sauvegardées ou du moteur de référence.
  Le remplacement direct de `Settings.gui_scale_inputs` a été refusé par le
  prébuild ; les helpers ciblent uniquement les wrappers de la crate jeu.
  Les zones cliquables et les cases colorées d'ODIN partagent le rectangle du
  coffre affiché. CUSTOM_GUI masque les boutons d'inventaire et leurs clics.
- Clics **uniquement manuels** : même conversion Odin en bouton milieu/CLONE,
  sauf clic droit Rubix en PICKUP droit ; protection initiale 500 ms ;
  Numbers accepte uniquement le prochain, Rubix seulement le bon sens,
  Melody les boutons 16/25/34 même hors alignement.
  La souris passe par le hook conteneur mutable sans délai ajouté ;
  les touches reçues par un hook écran en lecture seule mettent le geste en file
  pour le prochain tick client mutable ; aucune boucle de résolution/réémission.
- Prédiction strictement visuelle, sans écriture de stack : retire les solutions
  cliquées, prédit les rotations Rubix, réconcilie les confirmations serveur
  (une transition par clic répété), abandonne une prédiction après 600 ms.
- Numbers reproduit aussi les labels des solutions au-delà des quatre cases
  vertes ; Rubix n'ajoute plus de signe `+` absent d'Odin et utilise l'ordre
  orange/yellow/green/blue/red pour les égalités ; Melody n'invente plus `CLICK`.
- Simon : suggestions visibles dès les signaux observés, sans attendre la
  réapparition des boutons ; FILLED_OUTLINE de référence, alpha 127 au contour,
  moitié de cet alpha au remplissage, inflation 0.00005, contour 3 px.
- I4 : remplissage cyan/magenta alpha 127, **sans contour**, sans restriction
  de distance supplémentaire au rendu. Arrow Align : textes sans test de
  profondeur, comme le `drawText(..., false)` de référence.
- Complétion I4 : message du joueur local ou métadonnée serveur `Active`,
  bornés à P3 et à la boîte de salle Odin [20,100,30] → [89,151,51].
  Reset des marques, message local `Sharp shooter device complete (Chat/Entity)`,
  préfixe Odin de référence, titre vert **Device Complete** via le HUD natif
  (0/20/5 ticks) et son UI `note_block.pling` volume/pitch 1. Une seule alerte,
  aucun message de groupe ni paquet de jeu. Observer passif
  `src/mixins/device_active_name.rs` ; aucun scan heuristique du nom affiché.

Validation locale : **115 tests**, `tools/test_geometry.sh`, formatage et
`git diff --check` réussis. Build officiel isolé :
**`native-7ec3f5b-43a21f1e705f`**.
Capture avec client distant, serveur/proxy et compositeur headless isolés :
fond sombre, objets masqués, quatre verts et labels visibles en mode ODIN.
Le proxy confirme **zéro clic/action joueur sans entrée manuelle**.
Capture de l’essai isolé : `odin-order.png`.
La comparaison pixel à pixel avec un client Java Odin n'est pas encore faite :
ne pas présenter ce port comme visuellement indiscernable avant cette comparaison.
Les annonces automatiques de groupe et points de visée optionnels (désactivés
dans les réglages de référence) ne sont pas ajoutés par ce lot. Les trois aides devices restent
passives ; aucun clic, visée ou tir automatique.

## Terminaux et devices Odin — 16 décembre

Référence : JAR installé `Odin-0.3.6.jar`, classes `TerminalTypes`,
`terminalhandler/{Numbers,Panes,StartsWith,SelectAll,Rubix,Melody}Handler`,
`TerminalSolver`, `SimonSays`, `ArrowAlign`, `ArrowsDevice` et leurs callbacks
d'événements décompilés. Les trois devices appartiennent bien à **Odin** ;
aucun mod séparé nécessaire pour ces aides.

Configuration Prism auditée : Terminal Solver, Simon Says et Arrow Align
étaient désactivés ; Arrows Device activé. La demande actuelle active les
solvers portés. Couleurs et logique issues des réglages sauvegardés, notamment
Rubix FEWEST_CLICKS, les quatre verts Numbers, les trois couleurs Simon Says,
cyan pour les cibles touchées et magenta pour la cible Arrows Device.

### Implémentation

- `src/terminals.rs` remplace le rendu générique antérieur :
  - **Panes** : tous les panneaux rouges non corrigés.
  - **Numbers** : quatre prochains nombres triés, couleurs Odin et étiquettes.
  - **Starts With** : préfixe du nom affiché, exclusions black pane/glint.
  - **Select All** : préfixes Odin et alias ink/lapis/cocoa/bone/wool/cactus/
    rose/dandelion/silver ; pas de confusion blue/light blue ou gray/light gray.
  - **Rubix** : grille complète 3×3, minimum global de clics, cible verrouillée
    jusqu'à fermeture/changement de menu. Clics gauches positifs verts,
    droits négatifs rouges, labels signés ; option left-only disponible.
  - **Melody** : marqueurs magenta haut/bas, curseur vert, CLICK uniquement
    quand le curseur et la colonne correspondent sur le bouton lime actif.
  - Les titres reconnus sont bornés, pas de détection d'un menu Harp quelconque.
    Une glint override explicitement false ne signifie plus « déjà résolu ».
  - Correction du rendu précédent qui passait des coins opposés à
    `DrawContext.fill` (il attend x/y/largeur/hauteur).
  - Tooltips masqués sur les vrais terminaux afin de ne pas couvrir la solution.
- `src/devices.rs` :
  - **Simon Says** : séquence des transitions sea_lantern → obsidian, règle
    initiale reverse/skip d'Odin ; suggestions une fois les boutons réapparus ;
    vert, or, rouge pour l'ordre restant. Avancement sur bouton activé
    **confirmé par le serveur**, jamais sur un clic anticipé.
  - **Arrow Align** : neuf configurations exactes d'Odin, reconnaissance par
    disposition des frames arrow, nombre de clics modulo 8, vert/or/rouge.
    Pas de solution inventée pour une grille manquante ou inconnue.
  - **Arrows Device / I4** : emerald → blue marque une cible touchée en cyan ;
    blue → emerald indique la cible courante en magenta.
  - Phase P3 ouverte uniquement par la ligne exacte de Goldor, fermée à
    « The Core entrance is opening! » / entrée Necron / sortie de donjon /
    changement de level. Une reconnexion en milieu de phase sans cette
    preuve ne reconstruit pas arbitrairement l'historique Simon.
- `src/mixins/device_blocks.rs` : observation passive des mises à jour reçues
  (`server_block`, aussi appelé pour chaque entrée SectionBlocksUpdate),
  filtrée aux positions des devices avant conversion de states.
  File bornée à 256 transitions, ordre préservé, scope LevelRef et durée de
  validité contrôlés ; débordement invalide les suggestions.
  Les derniers states **reçus** sont conservés séparément de la prédiction
  vanilla : une confirmation powered=true n'est pas perdue si le client
  avait déjà prédit cet état ; les notifications serveur identiques sont dédupliquées.
  Le hook global SDK `block_changed` est **serveur uniquement** : il n'est pas
  utilisé à tort pour le client distant.
- L'observateur existant `src/mixins/tic_tac_toe.rs` fournit également les
  frames arrow reçues avec leur rotation ; snapshots expirés ignorés.
  Aucune modification du moteur, de bloc, d'entité, de paquet ou de rotation.
- Configuration dans `data/skyblock_core/config.json` :
  `dungeon_features.terminal_solvers` existant, `terminals.{rubix_left_only,melody}`,
  `devices.{simon_says,arrow_align,arrows_device}`.

### Périmètre et validation

Port de la **logique de solution** dans la vue normale du conteneur :
pas de reproduction de la GUI custom ODIN/Compose, de redimensionnement global,
de prédiction client, de click-blocking, de sons/annonces de chat, ni des points
de visée optimisés optionnels d'Arrows Device (désactivés chez l'utilisateur).
Tous les clics restent manuels et passent par le menu vanilla inchangé.

Essai avec client natif distant hors écran et serveur/proxy isolés :
quatre numéros colorés visibles ; séquence Simon rendue puis avancée par une
mise à jour serveur ; cibles Arrows Device magenta/cyan ; configuration
Arrow Align reconnue avec **5** clics restants sur chaque frame ; disparition
des labels à la fin de P3. Proxy : **aucun paquet de clic de menu ou d'action
joueur émis par les solvers**. Captures `terminal-order.png`,
`device-{simon,simon-ack,arrows,align,phase-exit}.png` sous
un environnement isolé.
Validation sur Hypixel encore nécessaire.

`cargo fmt`, `cargo test` (**109 tests réussis**), `bash tools/test_geometry.sh`
et `git diff --check` : OK. Aucun commit ni écriture dans l'instance Prism.
Les captures vérifient le premier build de ce lot ; le dernier correctif de
confirmation prédite est couvert par un test de régression dédié.
Build natif officiel final isolé : **`native-7ec3f5b-4ec1cef16537`**.
Reconstruire dans le launcher personnel avant de jouer ; le build isolé
n'y est pas installé.

## Économie : profits de donjon, Item List et prix — 16 décembre

### Audit de la configuration réelle

Instance lue : Prism `SkyBlock Enhanced (Hypixel)`, Skyblocker
`6.12.0-beta.2+26.2`, Skysoft `0.1.33`.

- Skyblocker `dungeons.dungeonChestProfit` : calcul et Croesus activés,
  essences incluses, Kismets exclus, seuil neutre 1 000, gris foncé / vert
  foncé / rouge / bleu incomplet.
- Skyblocker fournit bien les prix des tooltips : son `itemTooltip` active
  Lowest BIN et Est. Item Value. Les nombreuses autres lignes actives dans
  cette configuration ne sont **pas** reprises : la demande courante limite
  explicitement les lignes aux deux précédentes pour AH et aux trois
  NPC Sell / Bazaar Sell / Bazaar Buy pour Bazaar.
- Skysoft Item List activée, échelle 1, 9 colonnes maximum, hauteur automatique,
  objets vanilla visibles, Tab pour rechercher, clic droit pour effacer,
  I pour Info, A pour favoris, touche décimale du pavé numérique pour masquer.
  Les prix de tooltips Skysoft sont désactivés dans son fichier.

Classes réellement décompilées : Skyblocker `CroesusProfit`, `ChestValue`,
`ItemUtils.getItemPrice`, `TooltipInfoType`, `EstimatedItemValueTooltip`,
`NetworthCalculator`, puis sa dépendance embarquée
`networth-calculator-1.0.5` (`ItemCalculator`, `PetCalculator`, modifiers et
metadata). Skysoft `ItemListController`, `ItemListLayout`, `ItemListSearch`,
viewer/panels, catalogue, updater et `SkyBlockPriceData`.

### Implémentation

- `src/economy.rs` : sources publiques sans clé ni authentification :
  Skysoft `api.findthesoft.com/bazaar` (20 s), `/lowest-bins` (120 s),
  API Hypixel resources/items (24 h), catalogue et recettes SkyblockAPI Repo
  `cloudflare/1_21_5/{items,recipes}.min.json` (24 h).
  Les moyennes trois jours hysky servent seulement à la **valorisation**
  comme Skyblocker, pas à une ligne de prix supplémentaire.
  Normalisation des variantes NEU de Skysoft (`MUSIC_RUNE;3`, `SPIRIT;4`)
  vers les IDs canoniques du catalogue. Le Lowest BIN pet Skysoft est le
  minimum de sa variante de rareté, pas une promesse de prix au niveau courant.
- HTTPS natif via ureq + native-tls, vérification de certificats active.
  Requêtes et parsing JSON en workers, délai global 45 s, limite 32 Mio,
  six sources fixes, une requête maximum par source, nouvelle tentative après
  60 s en cas d'erreur. Aucun blocage réseau dans le rendu.
  Le HTTP du SDK est serveur uniquement et ne doit pas être détourné.
  Native TLS évite le conflit du fournisseur statique ring avec le prébuild.
  Versions transitives `jobserver`, `zlib-rs`, `windows-sys` alignées sur le SDK
  officiel dans Cargo.lock ; aucun changement du moteur.
- Cache par instance `skyblock_core/market_*.json`, priorité aux données
  mutables de l'instance. Une erreur conserve les dernières données valides.
  Les prix absents ne deviennent jamais zéro ; données marché de plus de
  dix minutes signalées périmées, pas présentées comme fraîches.
  Ni caches marché temporaires ni prix figés de test embarqués dans le mod.
- `data/skyblock_core/item_variants.json` : 1 162 entrées enchantements/pets
  niveau 1 manquantes du catalogue général, importées du Skysoft installé avec
  `tools/import_skysoft_catalog.py`. Aucun JAR, classe ou fichier Mojang copié.
  Lore d'enchantements conservé ; pas de stats pet calculées à partir de
  placeholders. Les autres items et recettes se chargent depuis le repo public.
- `src/item_browser.rs` : panneau de slots de 18 px à droite, marge 4 et
  intervalle inventaire 5, réduction du nombre de colonnes si nécessaire.
  Recherche multi-mots insensible à la casse, filtres `@skyblock/@vanilla`,
  tags `#`, classement nom exact / début de mot / contenu.
  Tab, caractères Unicode, sélection globale, collage, édition et Escape ;
  clic droit efface ; double clic du champ active le surlignage du contenu.
  Pagination boutons/flèches/molette, favoris persistés, fonds de rareté.
  Clic gauche/droit ou I ouvre un viewer **local** Info / Recipes / Uses :
  lore, prix, ingrédients/quantités, liens vers leurs fiches, historique retour,
  coûts coins/durée pour forge/Kat, recettes multiples.
  Le viewer reste au-dessus du conteneur sans le fermer ni cliquer dedans.
  Aucun achat, craft, transfert, commande AH/Bazaar ou paquet au clic du viewer.
  ⚙ propose les trois interrupteurs Bazaar demandés, sauvegardés dans
  `skyblock_core/item_list.json`, sans supprimer les champs inconnus.
- `src/chest_profit.rs` : lecture passive des coffres de sélection
  `Catacombs - Floor ...` / `Master Catacombs - Floor ...`, contenu/lore,
  quantités, livres ultimate, essences, coût coins/FREE. Profit compact sur
  chaque coffre et montant complet dans son tooltip. Meilleur profit positif
  en vert ; deuxième en jaune s'il dépasse deux clés de coffre, comme la
  référence. **Sécurité supplémentaire** : pas de recommandation si l'un des
  coffres a des prix inconnus/périmés ou un coût absent.
  Vue `Wood/Gold/Diamond/Emerald/Obsidian/Bedrock Chest` : profit total au-dessus
  du menu, valeur des stacks reçus moins le coût du bouton Open Reward Chest,
  essences incluses et Kismet exclu par défaut. Aucun coffre ouvert par le mod.
- `item_tooltip` ajoute seulement les lignes demandées, avec quantité totale du
  stack. La couche texte est redessinée en dernier pour éviter que les highlights
  inventaire et l'Item List couvrent les prix ; tooltips avec image préservés.
- `src/valuation.rs` : estimation du **stack réel**, pas seulement son BIN :
  prix de base / moyenne, enchantements (dont ultimates combinés), pommes de
  terre, recomb, scrolls Wither, reforges, étoiles/essences, gemmes et slots,
  outils/drills, livres d'amélioration, skins/dyes/runes/enrichissements,
  Midas et pets selon XP avec coefficients d'application du JAR.
  Une composante non cotée est explicitement `partial`. Les anciennes
  combinaisons d'attributs/prestige ne sont pas encore valorisées complètement :
  elles sont signalées partielles plutôt que déclarées identiques au JAR.

### Limites du port

Ce lot porte l'Item List **d'objets** et ses fiches prix/recettes/usages, pas
l'intégralité des écrans secondaires Skysoft : mobs, graphiques historiques,
enchères individuelles, boutons d'achat, warps NPC et regroupement interactif
des familles de tiers restent hors du port courant. Les tiers sont recherchables
individuellement. Les textures/icônes utilisent les matériaux/profils disponibles
dans Horizon, pas un resource pack Hypixel téléchargé automatiquement.
Les prix sont informatifs, sans taxes de revente soustraites arbitrairement ;
le calcul de coffre reprend le prix de vente Bazaar ou le Lowest BIN.
Les données partielles ne constituent pas une estimation garantie du marché.
Validation Hypixel utilisateur encore nécessaire.

### Validation de ce lot

- `cargo fmt`, `cargo test` : **99 tests réussis**, aucun échec.
- `bash tools/test_geometry.sh` et `git diff --check` : OK.
- Build natif officiel isolé : **`native-7ec3f5b-c9b52981e6a7`**.
  Non installé dans le launcher personnel ; reconstruire avant de jouer.
- Client distant hors écran avec serveur/proxy local : recherche Hyperion,
  fiche avec Lowest BIN et Est. Item Value, recette et navigation locale ;
  aucun paquet de clic de conteneur pendant ces interactions.
  Tooltips d'une arme améliorée et d'un stack Bazaar observés.
  Coffres Croesus synthétiques : prix par coffre, meilleur en vert, tooltip
  profit ; menu Bedrock Chest : profit total au-dessus du conteneur.
  Captures de l’essai local conservées hors dépôt.
  Les captures précèdent les derniers ajustements couleur/alias ; ceux-ci
  sont validés par tests et compilation native, pas par connexion Hypixel.
- Aucun commit ni modification de l'instance Prism.

## Spirit Leap et inventaire Skysoft — 16 décembre

### Correction après essai utilisateur : menu vanilla et objets jetables

Le premier build `df44f40686e7` compilait mais utilisait deux lectures qui ne
fonctionnent pas sur un serveur distant : `PlayerRef::name` passe par l'identité
LAN serveur, et `PlayerRef::inventory_slots` refuse explicitement `remote`.
Conséquences : classe locale inconnue donc overlay Leap jamais activé ;
protection du stack tenu jamais trouvée. Les tests purement algorithmiques
précédents ne validaient pas ces chemins d'intégration.

- Identité locale : snapshot passif du **profil de connexion** dans le mixin
  sidebar déjà présent, borné au LevelRef ; fallback UUID du tab, jamais choix
  d'un équipier arbitraire. Les classes restent lues depuis les textes du tab.
- Stack tenu : `ClientHost::local_held_stack(Hand::Main)`, vraie lecture client.
- Nouveau mixin du mod `src/mixins/protected_drop.rs`, HEAD de `remote_drop` :
  décision sur l'UUID du stack **au moment de l'action**, avant toute prédiction.
  Protégé hors donjon ou Ctrl-Q : aucun retrait, aucun paquet de drop.
  Protégé en Catacombes, exception ultimate activée, Q simple : synchronisation
  vanilla du slot sélectionné et **un seul intent DROP_ITEM (action 5)**,
  sans `take_held_drop`, suppression prédite ni swing. Pas d'action 4.
  Hypixel doit traiter cet intent comme l'ultimate ; les corrections serveur
  restent autoritaires. Aucune action spontanée ni paquet d'ultimate automatique.
- Snapshot de protections borné au monde courant et rafraîchi au tick ; les
  protections de conteneur et les liaisons existantes restent inchangées.

Validation **du vrai prébuild officiel**, client distant offscreen et serveur
local isolés, avec de vrais conteneurs :

1. Tab reçu : local Mage, Healer vivant et Tank mort ; capture `leap.png`
   examinée : overlay personnalisé, quatre boutons fixes, Healer en 3,
   emplacement du Berserker absent conservé et Tank rouge/dead en 4.
2. Touche 4 : aucun clic réseau. Touche 3 puis clic souris sur le Healer :
   `ContainerClick` sur le slot de menu 13, stack attendu confirmé côté serveur.
3. Q avec l'épée protégée : **un seul paquet action 5**, épée conservée
   dans la main du client sans correction d'inventaire du serveur. Le proxy de
   test intercepte cet intent comme le ferait l'ability Hypixel ; ce n'est pas
   une preuve d'exécution de l'ultimate sur Hypixel.
4. Ctrl-Q protégé en donjon et Q protégé au Hub : aucun paquet de drop,
   épée conservée. Objet non protégé : drop vanilla encore fonctionnel.

Résultats assertions : `results.json` et capture `leap-final.png` dans ce
dossier isolé ; le pilote de test n’est pas livré.
Client, serveur, proxy et compositor de test arrêtés après les essais.
Build officiel : **`native-7ec3f5b-233b26458a77`**, uniquement installé dans le
launcher isolé. 84 tests Rust, géométrie, fmt et diff-check passent.
L'instance personnelle doit être recompilée avant de retester sur Hypixel.

Références installées réellement décompilées : Skyblocker 6.12.0-beta.2
(`LeapOverlay`, `DungeonPlayerManager`, `DungeonClass`) et Skysoft 0.1.33
(`SlotBindingGraph`, `SlotBindingManager`, `ItemProtectionManager`,
`ItemProtectionManagerKt`). Les autres menus Odin/Noamm/SkyHanni ont été
consultés ; aucune dépendance à leurs JAR n'est ajoutée.

### Spirit Leap

- `src/leap.rs` observe les entrées de groupe du tab, garde la dernière classe
  connue d'un mort et applique la grâce de deux secondes après le message ghost.
- Ordre demandé : Archer, Berserker, Healer, Mage, Tank, **sans sa propre classe**.
  Les quatre positions ne se compactent jamais selon les morts/absents :
  Archer → Healer en 2 ; Mage → Healer en 3.
- Touches physiques 1–5 (`& é " ' (` sur AZERTY) et clic gauche sur les boutons.
  La cinquième touche est consommée sans cible lorsqu'il reste quatre rôles.
  Mort/offline/absent : aucun clic envoyé. Classe locale inconnue : garder le
  menu vanilla plutôt que deviner l'ordre. Classe en double : désactiver son
  bouton, sans choisir arbitrairement un équipier ni déplacer les autres rôles.
- Grille Skyblocker de boutons 130×50, espacement 8, échelle configurable,
  couleurs de classes d'origine, têtes issues des stacks reçus, états dead/offline.
  Le dessin utilise les widgets Horizon ; ni textures Skyblocker ajoutées,
  ni carte cliquable supplémentaire dans ce menu.
- Les hooks clavier/souris écran sont en lecture seule : une demande explicite
  est transmise au tick client suivant, vérifiée contre le **même MenuRef**,
  puis contre les cibles/états actuels avant le pickup vanilla. Escape/inventaire
  ferment pareillement le menu ; une fermeture annule la demande en attente.
  Aucune ouverture automatique de Spirit Leap ni choix automatique de cible.
- `spirit_leap.enabled/scale` dans `config.json`. Le placement manuel des
  classes via une future interface d'options reste volontairement à venir.

### Protection et liaisons

- `src/protection.rs` normalise les UUID SkyBlock complets ou compacts en UUID
  minuscules avec tirets. `src/inventory.rs` charge d'abord les données mutables
  de l'instance, sinon les ressources du mod. Les écritures JSON conservent
  les autres champs du profil ; un échec d'écriture annule le changement en mémoire.
- L : toggle sur le stack survolé de l'inventaire joueur, armure/offhand compris,
  sans répétition automatique. Les 52 protections importées sont conservées.
  Marqueur ✦ jaune `0xc5ffff82`, ombré, en bas à droite des stacks protégés,
  même dans les slots de stockage.
- Blocage client de Q/Ctrl-Q dans les conteneurs, pickup hors panneau avec
  curseur protégé, et ventes de stacks joueur (clic, shift-clic, touches hotbar).
  Les titres exacts du code Skysoft sont **Create Auction** et
  **Create BIN Auction** (BIN en majuscules, contrairement au résumé initial),
  ou une ligne de lore nettoyée exactement égale à `Click to sell!`.
  Un slot vide n'est pas assimilé au stack du curseur.
  Les drops physiques en jeu sont bloqués hors donjon ; l'exception
  `allow_dungeon_ultimates` transmet uniquement le Q simple des ultimates en
  Catacombes, sans retrait prédit (correction détaillée ci-dessus).
  Messages de drop masqués comme dans la configuration utilisateur ; messages de
  toggle/vente conservés, avec préfixe du port `[SkyblockCore]`.
- O maintenu depuis un slot joueur : liaison au slot de relâchement ; retour
  au slot initial déjà lié : suppression de ses liaisons. Au moins un côté
  hotbar, slots 0–39 seulement, pas d'offhand ni de SkyBlock Menu en slot 8.
  Couleur rose utilisateur, remplissage 25 %, lignes 80 %, partenaire blanc
  au shift-survol, aperçu de drag et tooltips d'erreur de la référence.
  Les tooltips vanilla sont masqués pendant O.
- `src/bindings.rs` porte réparation, préférence d'ancrage et conflits du
  graphe Skysoft : plusieurs partenaires d'un ancrage sont valides ;
  shift-clic de cet ancrage ambigu consommé **sans échange**. Sinon, un
  seul `MenuClick::Swap`, index de menu et index hotbar correctement distingués.
- Les sept paires utilisateur sont dans `data/skyblock_core/slot_bindings.json`.
  La copie mutable utilise `skyblock_core/slot_bindings.json`, champ `slotBindings`.
  Interrupteurs `inventory_features.item_protection/slot_bindings` dans la config.
  Disponibilité bornée au SkyBlock observé (titre sidebar ou tab), remise à zéro
  des entrées/drag à la fermeture ou sortie. Le mixin sidebar existant copie
  maintenant aussi le titre d'objectif, sans changer le moteur ni les scores.

Exception d'interaction limitée aux actions manuelles demandées : leap et
shift-swap. Les solveurs, cartes, déplacements et observations restent passifs.
Ces protections filtrent les entrées locales ; elles ne constituent pas une
garantie serveur et n'interceptent pas les paquets émis par d'autres mods.
Tests hors jeu : ordre fixe, rôles absents/morts, classes dupliquées, parser tab,
UUID, titres/lore de vente, graphes/réparation/conflits, drag, ambiguïté et
persistance préservant les champs inconnus. Validation visuelle Hypixel à faire.

Validation finale : 83 tests Rust réussis, `tools/test_geometry.sh`,
`cargo fmt --check` et `git diff --check` propres. Build officiel
`native-7ec3f5b-df44f40686e7` compilé et sélectionné **uniquement** dans
une instance distincte de l’instance de jeu.
Le prébuild officiel expose `Objective.display_name` comme JSON : le mixin
lit donc `objective.display_text().plain()`, compatible avec ce prébuild et
le SDK local. Aucun lancement du jeu, moteur modifié ou commit dans cette passe.

## Tic-Tac-Toe — port effectif Skyblocker, 16 décembre

Source réellement activée : `config/skyblocker.json`,
`dungeons.puzzleSolvers.solveTicTacToe=true`, JAR installé
`skyblocker-6.12.0-beta.2+26.2.jar`. Classes `puzzle/TicTacToe` et
`utils/tictactoe/TicTacToeUtils` réextraites/décompilées pour cette passe.
Les U utilisateur 16:39:32/33 UTC identifient correctement la salle
`Tic Tac Toe`, core `-738945309`, pivot `(-42,-42)`, rotation 2.
Le problème était le scanner volontairement bloqué sur
`InsufficientEvidence`, faute d'API publique des cartes de cadres.

Cette limite est maintenant contournée par le mixin natif passif
`src/mixins/tic_tac_toe.rs`, HEAD de `draw_scoreboard` : copie des
positions de cadres portant un MAP_ID et du pixel central reçu (8256),
X=114 / O=33, même stockage natif que le rendu vanilla. Aucun paquet,
clic, placement ou changement d'entité par le mod. Le hook scoreboard
est utilisé car patcher `frame_geometry` entraîne une erreur du générateur
officiel (`PREPARED_FRAMES` thread-local non remonté dans le patch).

**Important : il n'existe pas neuf cartes de coups dès le départ.**
Comme Skyblocker, reconstruire les neuf cases relatives
`(8,72-row,17-column)` depuis les seuls coups présents. Une carte sans
données, une couleur inconnue ou des doublons sur une case invalident
la lecture ; ils ne sont pas assimilés à du vide. Les autres cartes
hors plateau n'interviennent pas. Snapshot borné au LevelRef courant et
âgé de moins d'une seconde. Vérification du tour (X=O+1), des victoires
et plateau plein avant suggestion, invalidation de scope existante conservée.

Algorithme porté de `TicTacToeUtils.alphabeta`, y compris son calcul de
profondeur. Un seul coup parmi les ex aequo est affiché (premier dans
l'ordre relatif des cases ; le JAR départage via l'ordre interne fastutil).
Rendu Skyblocker : cube de la case, vert pur, remplissage 50 %, contour
5 px, visible à travers les murs.

Oracle de test : `tools/TicTacToeOracle.java` invoque par réflexion la
classe **du JAR installé**, avec fastutil 8.5.18, sans réimplémenter son
calcul. `tools/skyblocker_ttt_oracle.txt` contient les masques de meilleurs
coups des 2 097 plateaux non terminés où O doit jouer. Test Rust exhaustif :
masques identiques pour les 2 097 plateaux. Tests supplémentaires : géométrie
des quatre rotations (dont la position utilisateur négative), cartes
manquantes/inconnues, hors plateau, tour adverse/fin, boîte verte.

Essai client/serveur officiel isolé : colonne/core et pivot de la salle
utilisateur reproduits, vraies cartes NBT envoyées par le serveur local.
Après X au coin : `board=[88,0,0,0,0,0,0,0,0]`,
`best_moves=[[-50,71,-58]]`, `Suggested` ; capture
`ttt-center-highlight.png` confirme la boîte centrale verte.
Après O au centre : aucune suggestion pendant le tour adverse.
Ces tests synthétiques ne sont pas une validation Hypixel utilisateur.
Build natif final isolé : `native-7ec3f5b-8f4554e5f657` (71 tests,
oracle 2 097 plateaux, `cargo fmt --check` et `git diff --check` propres),
incluant le diagnostic U natif `tic_tac_toe_native`. Validation Hypixel
utilisateur encore nécessaire.
Les anciennes mentions de blocage item-frame/API ci-dessous sont supersédées.

## Ice Fill — tracé épuré demandé par l'utilisateur

Retour utilisateur : plus de tracé dans le build `b5fcad9cf63f`.
Les captures U du 16 décembre 16:35:42 UTC montrent un core Ice Fill
`-1936614296` à `(-25,-25)`, avec une barrière à Y72 ; faute de core
reconnu, le détecteur se rabat sur Silver Sword à l'ouest. Remplacer
uniquement cette barrière par de l'air dans la signature donne exactement
le core connu Ice Fill `-1404774853`.
`room_signature_hash` accepte cette normalisation **uniquement** lorsqu'elle
aboutit à l'un des trois cores Ice Fill connus. Aucun changement de
signature pour les autres salles, ni du calcul ou de la géométrie du chemin.
Régression basée sur la colonne complète du U : hash brut, hash normalisé,
signature d'origine et absence d'effet sur une autre colonne vérifiés.
67 tests et build officiel isolé réussis : `native-7ec3f5b-82995be08a24`.
Confirmation en jeu encore nécessaire ; rien installé dans le client actif.

Le rendu Ice Fill utilise désormais uniquement une ligne rouge opaque
`0xffff0000` de 3 px suivant le chemin de chaque palier, sans carrés/boîtes
par bloc et sans liaison entre altitudes. La résolution des chemins,
leurs coordonnées et les autres solveurs sont inchangés.
Test de géométrie dédié : quatre segments exactement sur trois paliers,
couleur/largeur/positions et absence de liaison inter-palier vérifiées.
66 tests, `tools/test_geometry.sh`, formatage, `git diff --check` et
build officiel isolé réussis : `native-7ec3f5b-b5fcad9cf63f`.
Le build n'est pas installé automatiquement dans l'instance personnelle.

## Validation utilisateur et port des splits — 16 décembre

L'utilisateur confirme maintenant : **« la carte marche parfaitement, la door
aussi »**. Les chauves-souris qui descendent restent visibles volontairement :
le filtre cible les blocs tombants, pas les bats. Ne pas retoucher la carte
validée pour ce lot de travail.

### Dungeon Splits Skyblocker

Nouveaux fichiers : `src/dungeon_splits.rs` et
`src/mixins/splits_sidebar.rs`. Référence réextraite du JAR installé
`skyblocker-6.12.0-beta.2+26.2.jar`, décompilation CFR 0.152 sous
un répertoire de travail hors dépôt :
`DungeonSplitsWidget`, `ElementBasedWidget`, `TableElement`,
`PlainTextElement`, `SkyBlockColors`.

- Démarrage sur les deux répliques exactes de Mort du JAR, pas sur l'entrée
  dans la zone ni sur un compte à rebours estimé.
- Blood Open : message d'ouverture ou l'une des huit phrases exactes du
  Watcher. Blood Clear : **« You have proven yourself. You may pass. »**,
  pas « That will be enough for now » (ce dernier reste l'alerte existante).
- Entrée boss puis étapes exactes F1–F7/M1–M7 ; F7 : Maxor, Storm,
  Terminals, Goldor, Necron ; M7 ajoute Wither King et n'arrête pas le
  chrono à la mort de Necron.
- Chrono monotone local, résolution ms, affichage `mm:ss.cc`, durée du
  segment courant, différence signée au record et temps cumulés comme
  `buildRows` de Skyblocker. Les messages répétés ne recomplètent pas
  une étape ; actionbar et messages hors donjon ignorés.
- Échec par `EXTRA STATS` sans fin complète ; timer figé et rouge.
  Réinitialisation à la sortie du donjon/changement de niveau.
- Lecture native passive de la sidebar réellement affichée, noms de scores
  formatés avec les préfixes/suffixes d'équipe, via un `HEAD` de
  `draw_scoreboard`. Aucun scoreboard écrit, aucune commande envoyée.
  Repli Tab si le nom d'étage exact y est fourni.
- En-tête et géométrie repris de `ElementBasedWidget` / `TableElement`,
  couleurs et trois colonnes du JAR, ligne courante encadrée. Le **style
  MINIMAL actif de l'utilisateur** supprime le contour extérieur malgré
  `draw_border=true` (celui-ci conserve les marges). Opacité effective
  du fond `0.8 / 2 = 0.4`. Position absolue `(200,4)`, échelle `1.0`.
- Configuration dédiée `dungeon_splits` dans `config.json`, interruption
  existante `dungeon_features.run_timers`. L'ancien timer « Run/Clear »
  n'est plus dessiné ; le panneau score/secrets existant descend sous
  le widget pour ne pas le recouvrir.
- Records de segments sauvegardés par étage dans le fichier de données
  d'instance `skyblock_core/dungeon_split_bests.json`, seulement après
  un changement, borne 32 Kio et au plus une tentative toutes les 5 s.
  **Limite :** records neufs propres à cette instance, pas de migration
  des records des profils Skyblocker de Prism ni de séparation des profils
  SkyBlock. Les libellés sont ceux d'`en_us`, langue active de l'instance.
- Diagnostic manuel `U` enrichi avec `dungeon_splits` (étage, running,
  success, temps ms et colonnes). Aucun dump automatique.

Tests déterministes : messages exacts des 14 étages, rejeu F7 complet,
M7/Wither King, doublons, actionbar, hors-donjon, échec et reset,
records par segment/différences positif-négatif et géométrie MINIMAL.
Essai client/serveur `7ec3f5b` en environnement isolé : étage réellement lu dans la
sidebar, démarrage Mort, Blood Open/Clear et fin F7 affichés et persistés ;
M7 reste `running=true` après Necron avec Wither King encadré.
La défaite Wither King a ensuite été rejouée : `running=false`,
`success=true`, chrono figé. Redémarrage complet du client de test :
les références F7 sauvegardées sont rechargées (`Blood Open 00:13.84`,
`Blood Clear 00:20.51`) et le timer repart à zéro, sans reprendre le
temps du run précédent. Captures `splits-floor.png`,
`splits-blood-camp.png`, `splits-f7-finished.png`.
Les répliques de test sont envoyées par le serveur de test, jamais par
le mod. Ce scénario synthétique ne constitue pas un run Hypixel réel.

Validation finale de ce lot : 65 tests (`cargo test` et
`tools/test_geometry.sh`), `cargo fmt`, `git diff --check` et compilation
contre le prébuild officiel réussis. Build :
`native-7ec3f5b-2bf853725d7b`, créé/sélectionné **uniquement dans le
launcher isolé de test** ; pas déployé automatiquement dans l'instance
personnelle. Pour installer puis éviter le retour accidentel à la nightly :

```sh
horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code
horizon-launcher play --instance skyblock --version native-7ec3f5b-2bf853725d7b
```

## État vérifié le 16 décembre — carte et animation des portes

Cette section remplace les anciennes conclusions ci-dessous sur `map_data`
et sur les chauves-souris des portes.

### Cause racine de la carte absente

La source **officielle** de `7ec3f5b`, récupérée depuis GitHub et conservée
dans une extraction locale `native_level_refs-official.rs`, fait passer
`level_map_data` par `native_world_data_allowed`, qui refuse le client.
La source du SDK dans le dossier personnel avait été modifiée auparavant
pour accepter une lecture client, sans changer le prébuild. Ne pas prendre
cette copie modifiée pour le comportement du binaire officiel.
Le désassemblage du `libhorizon_mod_host.so` officiel confirme le garde.

Preuve en client distant sur serveur local de test :
`selected_pixels=None`, `player_pixels=None`, mêmes epoch/dimension/génération,
alors que la carte tenue affiche les pixels. Changer de handle ne suffisait pas.

Le mod utilise maintenant un mixin natif `HEAD` sur
`Game::remote_map_item_data` : copie du stockage de carte utilisé par
`held_map`, application de la mise à jour en attente sur cette copie et
copie des décorations. Le paquet original est ensuite traité normalement.
Aucune modification du moteur/SDK installé, aucun paquet envoyé/annulé et
aucune donnée de salle utilisée pour fabriquer des pixels.
Le mixin `RETURN` avait été refusé par l'outil d'injection à cause des
closures présentes dans la fonction ; la variante `HEAD` compile officiellement.
Le cache est limité à 64 cartes et invalidé par le handle du niveau
(epoch, dimension, génération). L'ID dungeon sélectionné reste inchangé.

### Rendu Skyblocker

Références : JAR installé `skyblocker-6.12.0-beta.2+26.2.jar`,
`DungeonMap`, `DungeonMapTexture`, `DungeonMapLabels`, `DungeonMapUtils`,
`DungeonPlayerManager`, `DungeonClass` et `GuiHelper`.
Sources de travail décompilées hors dépôt.

- Config réellement lue : `SkyBlock Enhanced (Hypixel)/minecraft/config/skyblocker.json`.
  Position `(2,2)`, échelle `1.4`, 128×128 pixels, contour gris
  `0xffa0a0a0` d'un pixel à l'intérieur, sans fond opaque ni flou.
- Les sprites et la pose vanilla des décorations sont conservés.
  Les têtes font 8×8 pixels de carte, contour de classe 10×10, rotation
  `yaw+180`, skin et couche de chapeau. Ordre des joueurs du Tab
  indices 1/5/9/13/17, comme Skyblocker ; joueurs morts sautés.
- Calibration réelle : coin de l'entrée depuis Mort (ou salle Entrance
  identifiée), entrée verte 16/18 pixels, espacement `roomSize+4`,
  formule Skyblocker physique↔carte. Aucun placement de joueur par
  le centre/scale vanilla de la carte Hypixel.
- Labels de salles identifiées : géométrie Skyblocker, texte à `0.55`,
  couleurs de clear et contour noir. Les coches sont masquées uniquement
  dans la copie d'affichage, par remplissage quatre-connexe des couleurs
  34/30/18 ; entrée et salles non identifiées restent intactes.
- Totaux secrets issus des noms des ressources de salles Skyblocker,
  sauvegardés dans `data/skyblock_core/skyblocker_room_secrets.json`.
  Compteur observé dans l'actionbar par salle, total connu à coche verte.
  **Écart assumé :** si le compteur n'a jamais été reçu, `?/total`,
  pas un `0` inventé. Certains alias de noms de salles Odin/Skyblocker
  et l'identification des salles non visitées restent à vérifier.
- Suppression du « Plan local » : aucune substitution visuelle à la carte.
  Attente explicite si aucun pixel reçu. Le reste du HUD est décalé à droite
  pour ne pas recouvrir la carte.
- Correction d'un vrai bug de dessin : `DrawContext::fill` prend
  `[x,y,width,height]`, pas deux coins. Le rendu carte utilise maintenant
  les commandes `GuiDraw::Fill`, qui acceptent explicitement deux coins.
- Les fichiers de config d'instance prennent maintenant priorité sur les
  valeurs embarquées ; auparavant le fichier resource masquait ces overrides.

**Tests réellement exécutés :** client/serveur `7ec3f5b` isolés,
rendu Vulkan offscreen dans un
compositeur Wayland headless séparé. Aucun compte Microsoft/Hypixel utilisé,
aucune fenêtre ni saisie sur l'écran utilisateur.

Le journal de test relève `updates=1`, `selected_pixels=Some(16384)`,
`selected_nonzero_pixels=Some(664)` ; carte rendue puis conservée en
sélectionnant un slot vide. Capture des têtes avec contour Mage :
`fancy-head-test.png`. Les captures sont des scènes **synthétiques**,
pas une approbation visuelle en vrai donjon ni une comparaison pixel-perfect
avec un client Java Skyblocker. La parité totale ne doit pas être annoncée.

### Animation des portes : vraie logique des mods

JARs installés : Odin `0.3.6`, NoammAddons `1.3.7-26.2-legit`.
Décompilation des classes réelles, dont `RenderOptimizer$1`, sous
un répertoire de travail hors dépôt.
Odin retire localement les entités `FALLING_BLOCK` à leur ajout ;
Noamm filtre aussi ce type. Aucun des deux ne justifie le masquage
des bats supposé précédemment.

Le nouveau mixin `HEAD` cancellable sur `falling_model_vertices` saute
uniquement la soumission du modèle lorsque `render_filters.falling_blocks`
est actif. Contrairement à Odin, **aucune entité n'est supprimée** :
passagers, chauves-souris, physique, blocs du monde et réseau inchangés.
L'ancien masquage de bats près des portes a été retiré, ainsi que son
test devenu sans objet. Le test d'ouverture par air est conservé.

Preuve A/B isolée sur la même scène serveur gelée : le bloc est visible
avec `filter=false` (`render_calls=1201` dans le dump), puis absent avec
`filter=true`. Les deux bats restent visibles ; le bloc existe encore dans
les projectiles du client. Captures `filter-off-verified.png` et
`filter-on-verified.png`. Validation d'une vraie animation Hypixel encore
nécessaire.

### Livraison et suite

Les nouveaux builds sont **isolés et non déployés** dans l'instance réelle,
conformément à la règle de ne pas écrire dans les données personnelles
d'Horizon. Le dernier build de test avant les ultimes tests/docs était
`native-7ec3f5b-8b2161268760`. Le build final de cette passe est
`native-7ec3f5b-0a956a0be001`, avec 59 tests réussis, `cargo test`,
`tools/test_geometry.sh`, `cargo fmt` et `git diff --check` validés.
L'instance réelle reste sur l'ancien build.

Le widget Skyblocker des splits est la suite demandée. Décompilation faite
de `DungeonSplitsWidget` et de ses classes de rendu ; config active :
HUD haut/gauche `(200,4)`, échelle 1, bordure/titre/coins arrondis,
opacité 0.8. Les triggers exacts et listes F1–F7/M1–M7 sont disponibles
dans cette décompilation. Le timer générique existant n'est **pas** son port
identique ; ne pas le présenter comme tel. La validation de la carte
reste prioritaire.

This section records the Skyblocker and Odin bytecode checked before changing
`src/lib.rs`. The original JARs and CFR 0.152 output remain outside this repository.

## Room tile coordinates and pivot

| Fonctionnalité | Source de référence | Équivalent Rust | Écart Horizon assumé |
|---|---|---|---|
| Physical room tile | Skyblocker `DungeonMapUtils.getPhysicalRoomPos(double,double)` and `getPhysicalCornerPos(...)` | `dungeon_tile`, `dungeon_center`, `RoomProjection` | Horizon exposes block reads but not Skyblocker's map-room objects; the Rust code must reproduce the arithmetic explicitly. |
| Room core scan | Odin `WorldScan.getRoomCore(...)` | `scan_core` | The source scans `y=140` down to `y=11`, treating non-air/non-gold as the first room height. Horizon does not expose Odin's `LevelChunk`, so `LevelRef::block` is used at the equivalent coordinates. |
| 1x1 clay probe | Odin `DungeonRoom.get1x1Rotation(int)` and `clayProbePos(...)` | `rotation_probe_detail` | Odin passes the `highestBlock` found by `WorldScan` at the room **center** to *all* four candidate probes. Horizon has no chunk snapshot, so `LevelRef::block` is used. No fixed `y=99` is assumed: `99` is only the observed Gold result. |
| Multi-tile clay probe | Odin `DungeonRoom.resolveGeometryRotation()` and `resolveClayPos(...)`, `IVec2Kt.getSortKey` | `odin_clay_candidates` / `rotation_probe_tiles` | Ported Odin's `x*1000+z` extrema and straight/L offsets. With a complete tile set, the candidate must be blue at the top-left core height. With partial tiles, probe known tiles for blue and re-evaluate when more tiles load. This provisional fallback is **not** an exact Odin operation: Odin also uses connected map pixels ; `LevelRef::map_data` est maintenant confirmé disponible, mais la détection des salles n'exploite pas encore ces pixels. |

Skyblocker's physical coordinate calculation is:

```text
physicalPos = floorGrid((x + 8.5, z + 8.5), 32) - (8, 8)
```

For a tile `(tx,tz)`, the resulting room **corner** is therefore
`(-200 + 32*tx, -200 + 32*tz)`, and its scan/core center is corner `+15`.
Skyblocker's room corner is then selected from the segment extrema:

```text
NW = (segmentsX.first, segmentsY.first)
NE = (segmentsX.last + 30, segmentsY.first)
SW = (segmentsX.first, segmentsY.last + 30)
SE = (segmentsX.last + 30, segmentsY.last + 30)
```

**Important source boundary:** Skyblocker determines the room direction by
matching its loaded map-room templates (`Room.getPossibleRooms` and matching
logic), *not* by detecting a blue clay block. Odin detects blue clay to select
its own rotation. The Rust bridge currently interprets the location of that
clay as the Skyblocker physical-corner direction. That mapping is **not**
established by either JAR, so four-rotation chest-block diagnostics are
recorded before asserting parity. No clay means no projected waypoints, not
an anchor at world `(0,0,0)`. Odin's special Fairy fallback is intentionally
not used for projected secrets because it does not prove a Skyblocker anchor.
In-game U logs confirm SE for Long Hall (`chest_match=2/3`) and New Trap
(`2/2`); Slime and Archway still require the same in-game check.

## Relative/actual conversion

| Fonctionnalité | Source de référence | Équivalent Rust | Écart Horizon assumé |
|---|---|---|---|
| `relativeToActual` | Skyblocker `DungeonMapUtils.relativeToActual(Direction, physicalCornerPos, BlockPos/Vec3)` | `project_room_coords` | Horizon has no Skyblocker `Room.Direction`; `RoomProjection.rotation` stores the equivalent ordinal. |
| `actualToRelative` | Skyblocker `DungeonMapUtils.actualToRelative(Direction, physicalCornerPos, BlockPos/Vec3)` | Diagnostic/reference only; inverse must use the same four cases | Horizon does not provide a room object or vector type with these methods. |

Exact Skyblocker formulas, with `a=(corner.x,corner.z)` and relative
coordinates `(x,z)`, are:

```text
NW: actual = ( x + a.x,  z + a.z)
NE: actual = (-z + a.x,  x + a.z)
SW: actual = ( z + a.x, -x + a.z)
SE: actual = (-x + a.x, -z + a.z)

NW: relative = ( x - a.x,  z - a.z)
NE: relative = ( z - a.z, -x + a.x)
SW: relative = (-z + a.z,  x - a.x)
SE: relative = (-x + a.x, -z + a.z)
```

No extra axis inversion or reflection is part of the source algorithm.

## Starred mob association

| Fonctionnalité | Source de référence | Équivalent Rust | Écart Horizon assumé |
|---|---|---|---|
| ArmorStand lookup | Skyblocker `MobGlow.getArmorStands(Entity/Level,AABB)` | `scan_starred_entities` | Skyblocker inflates the entity AABB by `(0,2,0)` and excludes ridden entities. The user-required miniboss tolerance deliberately differs: ArmorStand feet Y must be between mob feet and feet +2.6, and horizontal squared distance must be `<1.2`. Horizon cannot reproduce the ridden-entity exclusion. |
| Starred test | Skyblocker `DungeonGlowAdder.isStarred(Entity)` | Any nearby ArmorStand name in `scan_starred_entities` | Skyblocker tests the first nearby ArmorStand's `getName().getString().contains("\u272f")` (`✯`); the user-required dy tolerance checks **any** ArmorStand matching `✯` within the bounded position query, rather than relying on unspecified client entity order. No private glyph or miniboss name is accepted. |
| Glow target | Skyblocker `DungeonGlowAdder.isStarred` receives the living entity, while `MobGlow.getArmorStands` finds its label | Tracked mob `EntityRef::kind` and feet position | Horizon `host.living(EntityRef)` API 382 **only resolves the local player on a client**. A documented allowlist of dungeon mob types replaces the client-side living check. Health and ridden-entity exclusion cannot be checked with this API. |

The inspected Skyblocker JAR contains no font/glyph mapping proving that
`\uE081` or `\uE088` means starred. The only bytecode-backed starred marker
found is U+272F (`✯`). The new diagnostic must therefore print all nearby
ArmorStand codepoints before any alternate glyph is accepted.
In-game U logs confirm U+272F on starred Super Tank Zombie and Speedy Zombie
Soldier, and private-use U+E075/E081/E083/E084/E088 on unstarred labels.
None of the private-use glyphs are accepted as starred markers.
The installed Prism resource-pack ZIPs' `assets/*/font/*.json` files were
also searched for these private-use codepoints; no mapping was found.

Debug appends via the only documented Horizon `ConfigFiles` operations,
`read` + `write` (the latter replaces the whole file; there is no native
append operation). It is bounded by the data-file size limit. `ConfigFiles`
has no documented asynchronous writer or `Send + Sync` contract, so no worker
thread captures this host-bound service. All automatic file writes on room
entry and during slow-phase sampling are **disabled**. Only an explicit `U`
request reads and appends the full dump, `ROOM_VERDICT` and accumulated
`SLOW_PHASE` counts; this requested dump can itself block and is not claimed
to finish within 4 ms.

`data/skyblock_core/config.json` may carry `core_aliases` as
`{"<signed decimal core>":{"room":"<existing room name>","validated":true}}`.
Only explicitly validated aliases are loaded at restart. A hash already
assigned in imported `rooms.json` cannot be overridden. Never assume an
unknown hash belongs to a room based only on adjacency; compare geometry and
chest matches in `U` before adding the local alias. The imported dataset is
unchanged. No automatic discovery or gameplay action is performed.

The imported Skyblocker secret JSON has **zero waypoints** for Rails, Pirate,
Silver Sword, Small Waterfall and Staircase; Skyblocker's names include e.g.
`Silvers Sword`, `Rail Track`, `Mini Waterfall` and `Stairs`, which cannot
be equated to Odin rooms by case/punctuation normalization alone. For rooms
without imported points, the bundled `stella_routes.json` supplies only
explicit CHEST/ITEM/ESSENCE/BAT/CRYPT/REDSTONE_KEY coordinates as a distinct
Stella source. This does **not** establish Skyblocker equivalence or verify
their in-game placement. Keys are matched ignoring case, spaces, hyphens and
underscores; startup diagnostics list point-bearing room count, unmatched
point keys and rooms still without points. Room core/BFS/terracotta resolution
does not depend on waypoint availability; `ROOM_VERDICT` reports the pivot
separately from `waypoints=NO_WAYPOINTS_FOR_ROOM`. Starred mob scanning and
outlines use a player-local dungeon query, independent of room projection.

### Pivot and door diagnostics

The world-relative waypoint projection no longer returns `NaN` for unresolved
pivots; render and secret matching still require a verified pivot. On rooms
without readable blue terracotta (or partially loaded shapes), a fallback
enumerates completions compatible with the **known core-matched tile set**,
then tests all four Skyblocker rotations against loaded chest blocks at the
imported secret coordinates. It accepts only a **unique positive match** with
readable evidence for competing candidates; `U` marks these pivots
`source=UNIQUE_CHEST_GEOMETRY`. Candidate shape bounds are retained until
new tiles are discovered; tile refresh then reruns the probe. This is
read-only and is not an invented guarantee that a symmetric 2x2 or partial
L with no blue clay/chest evidence has a determinable orientation. Door
openings alone do not identify the reference corner. Ambiguous or unloaded
evidence leaves waypoints disabled instead of placing them incorrectly.

Starred ArmorStand association first uses `xz² < 1.2`, `0 ≤ dy ≤ 2.6`;
if no strict candidate exists, it allows up to 6 blocks horizontally and
4 vertically, only if the nearest eligible living mob is unambiguous. Door
world boxes and map indicators use the same red (locked) or green (key
obtained) state. World boxes extend 2 blocks to either side of the detected
center column, perpendicular to travel. Key pickup is read from the chat or
tab text's explicit obtained/keys status, not generic mentions of a key;
the block scan removes an opened door when its door blocks disappear.
Wither/Blood key state is consumable: a chat message announcing that a
corresponding door was opened clears that key, so subsequent unopened
doors revert to red until the next pickup. Tab key status is treated as a
snapshot; only a newly appearing key can set it green again, preventing a
stale tab value from undoing the chat consumption. Wither and Blood are
tracked independently. Without an opening announcement (or a new explicit
key status), the mod cannot prove a key was consumed from the documented
client hooks alone. La consommation des clés Wither/Blood à l'ouverture des
portes (`dcfcb8c`) est validée en jeu sur le build
`native-7ec3f5b-cb6a7332bf10`.

## Solveurs de puzzles

### Première fournée — validée en jeu

Sur le build `native-7ec3f5b-cb6a7332bf10` (base `dcfcb8c`), les éléments
suivants ont été confirmés en jeu :

- consommation des clés Wither/Blood à l'ouverture d'une porte (`dcfcb8c`) ;
- solveur Blaze : libellé ArmorStand, tri Lower/Higher et boîtes ;
- solveur Three Weirdos : messages `[NPC]`, déduction correcte/erronée,
  position du coffre et boîtes vertes/rouges.

| Fonctionnalité | Source de référence | Équivalent Rust | Écart Horizon assumé |
|---|---|---|---|
| Blaze | Odin `BlazeSolver.getBlaze` / `onRenderWorld` | `blaze_stands`, `blaze_max_health`, `sort_blazes`, rendu dans `render_level_stage` | Le libellé ArmorStand est validé contre la forme Odin `^\[Lv+\d+] \ue07c Blaze [\d,]+/([\d,]+)❤$` sans dépendance regex. La valeur de tri est le HP maximal après `/`, tri décroissant pour `Lower Blaze` et croissant pour `Higher Blaze`. Le scan d'entités n'est fait qu'une fois par image et le rendu n'est plus soumis à `projection_complete` ; il exige seulement la salle `Lower/Higher Blaze` et des tuiles projetées. Validé en jeu sur `native-7ec3f5b-cb6a7332bf10`. |
| Three Weirdos | Odin `WeirdosSolver` et `PuzzleSolvers` | `parse_npc_message`, `classify_weirdo_message`, `weirdo_chest_position`, `record_weirdo_clue`, `resolve_weirdo_clues`, `invalidate_weirdos_scope` | Les répliques `[NPC]` reconnues sont conservées dans la tuile. Le solveur réessaie jusqu'à identifier un bloc coffre unique associé aux ArmorStands du même nom. Plusieurs stands qui mènent au même bloc sont dédupliqués. La position reprend l'offset Odin et la rotation de la salle ; sans rotation confirmée, une seule position valide parmi les quatre orientations est acceptée. |
| Rendu et état Three Weirdos | Odin `WeirdosSolver.onRenderWorld` | `WeirdosState` / `SolverStatus` et boîtes dans `render_level_stage` | Distinction explicite `Unknown` / `InsufficientEvidence` / `Suggested` ; une contradiction rend l'état `InsufficientEvidence` de façon persistante jusqu'au changement de salle/zone. L'état est invalidé sur changement de salle/zone, sortie des Catacombes ou désactivation de `room_analysis`. Le rendu vert (coffre correct) / rouge (coffres erronés) est indépendant du retour anticipé sur `projection.is_none()` et n'est affiché que si la salle `Three Weirdos` est confirmée. Aucune interaction, automatisation ou résolution serveur n'est ajoutée. Validé en jeu sur `native-7ec3f5b-cb6a7332bf10`. |

### Deuxième fournée — validée partiellement

L'instance utilisateur active principalement **NoammAddons 1.3.7** pour les
solveurs de puzzles (`NoammAddons/config/NoammAddons/config.json`). Les tables
de référence locales `quizSolutions.json` et `waterSolutions.json` ont été
copiées dans `data/skyblock_core/`. Boulder et Creeper Beams restent validés
en jeu. Quiz, Water Board et Teleport Maze sont portés en lecture seule et
restent à valider en jeu. Ice Fill suit les trois grilles fixes Skyblocker
et sa recherche est bornée. Ice Path est désactivé par défaut. Tic-Tac-Toe
reçoit ses observations client via le mixin natif passif décrit plus haut.

| Fonctionnalité | Source de référence | Équivalent Rust | Écart Horizon assumé |
|---|---|---|---|
| Boulder | Odin `BoulderSolver` (`onRoomEnter`, `onRenderWorld`, `playerInteract`) | `boulder_grid_key`, `boulder_steps_for_grid`, `scan_boulder_state`, `consume_boulder_click`, `boulder_render_step`, rendu dans `render_level_stage`, `data/skyblock_core/boulder_solutions.json` | La grille 6×6 est lue aux coordonnées relatives `x=24→6`, `z=24→9` pas -3 à `y=66` ; `air`/`cave_air`/`void_air` → `0`, tout autre bloc → `1`, toute lecture manquante → `InsufficientEvidence`. La clé doit exister dans le JSON Odin embarqué ; les étapes `[renderX,renderZ,clickX,clickZ]` sont converties par `project_room_coords` (rotation de salle, `terracotta_found` exigé) en conservant leur ordre. Seule la première étape restante est rendue (AABB 1×1×1 à `y=65`, vert `0xff55ff55`, `ThroughWalls`). Le clic est seulement observé dans `use_item_on_block` (`UsePhase::Block`, `event.click.pos`), avec `Flow::Continue` ; il retire la première étape dont `click` correspond. Horizon n'a pas de `RoomEnterEvent` ni de `BlockChangedEvent` client exploitable : scan immédiat à l'entrée dans la portée de salle, puis nouvelle tentative toutes les 500 ms uniquement tant que l'état n'est pas `Suggested` ; jamais de nouveau scan sur un état `Suggested` avant changement de salle/portée. Reset sur changement de salle/portée, sortie des Catacombs, changement de zone, `room_analysis`/option désactivés ou perte de projection. |
| Creeper Beams | Odin `BeamsSolver` (`recalculateLanternPairs`, `onRenderWorld`, `onBlockChange`) | `beam_pairs`, `beam_color`, `scan_beams_state`, `beams_render_pairs`, rendu dans `render_level_stage`, `data/skyblock_core/creeper_beams_solutions.json` | Les 13 paires Odin sont projetées par `project_room_coords` (rotation de salle, `terracotta_found` exigé). Les deux extrémités doivent être `minecraft:sea_lantern` ; une lecture de bloc indisponible pour l'une des extrémités rend l'état `InsufficientEvidence` sans suggestion partielle, aucune paire valide → `InsufficientEvidence`, au moins une paire → `Suggested`. Les couleurs cycliques Odin (or, vert, violet clair, cyan foncé, jaune, rouge foncé, blanc, violet foncé) suivent l'index d'origine de la paire ; une paire dupliquée par première position écrase la précédente et sa couleur comme dans la `ConcurrentHashMap` Odin. Rendu des deux boîtes 1×1×1 et d'un traceur `WorldLine` entre les centres, en `ThroughWalls`, avec alpha plein. Le coffre de fin est lu à la position relative `(15,69,15)` ; `chest_found` supprime le rendu des suggestions (équivalent de la complétion Odin, sans `BlockChangedEvent` client). Horizon n'exposant pas de changement de bloc client, un polling est fait toutes les 300 ms dans la salle confirmée, en plus du scan immédiat à l'entrée, avec reset sur changement de salle/portée, sortie des Catacombs/zone, option ou projection perdue. |
| Tic-Tac-Toe | Skyblocker `TicTacToe` / `TicTacToeUtils`, NoammAddons `TicTacToeSolver` | `puzzle_tic_tac_toe.rs`, `tic_tac_toe_state_from_maps`, mixin `tic_tac_toe.rs` | Le mixin observe le pixel 8256 (114 = X, 33 = O) des cartes reçues. Sans lecture fiable des cases jouées, le solveur reste `InsufficientEvidence`. |
| Ice Fill | Skyblocker `IceFill.BOARD_ORIGINS` / `updateBoard` / `solve`, Odin `IceFillSolver` | `scan_ice_fill_state`, `ice_fill_path_between`, rendu `WorldLine` | Trois grilles fixes (3×3, 5×5, 7×7), support lisible non-air, départ et arrivée au milieu de deux bords opposés. Recherche bornée à 250 000 nœuds par palier, en essayant d'abord les cases les plus contraintes. Chaque solution porte sur un palier complet, indépendamment de la disponibilité des deux autres. Le rendu ne relie pas deux paliers. Validation sur Hypixel encore requise. |
| Ice Path | Odin/Skyblocker board traversal | `ice_path_solution` | Désactivé par défaut (`puzzle_solvers.ice_path=false`) à la demande ; aucune logique active de rendu ou d'interaction. |
| Quiz | NoammAddons `QuizSolver` et `quizSolutions.json` | `puzzle_quiz.rs` | Le chat système détermine la réponse dès réception du choix correspondant, indépendamment de la détection de la salle. L'année SkyBlock est calculée selon la formule Noamm. Le HUD affiche la lettre et le texte ; une seule boîte verte apparaît lorsque l'orientation de la salle est connue. Les coordonnées Noamm relatives au centre sont converties en coordonnées de coin déjà vérifiées dans Horizon. Les transitions d'Oruo effacent l'ancien choix. Pas de clic automatique ni de blocage. Cette révision n'a pas été compilée ni testée en jeu. |
| Water Board | Skyblocker `WaterboardOneFlow`, `Waterboard.LeverType` et NoammAddons `WaterBoardSolver` / `waterSolutions.json` | `water_room_local`, `scan_water_board_state`, `observe_water_click` | Les offsets NoammAddons sont relatifs au **centre**, contrairement au coin Skyblocker employé par `project_room_block` : `(x,z) += (15,15)`. Ainsi `gate(0,56,4)→(15,56,19)`, `pattern(-1,77,12)→(14,77,27)`, et les sept leviers coïncident avec les `leverPos` Skyblocker (`quartz=(20,61,20)`, `water=(15,60,5)`). Scan à hauteur exacte y56/77/78, les sept blocs levier doivent être réellement lisibles ; pas de fallback inventé. Séquence JSON conservée, clics et début d'eau conservés entre rescans du même pattern/gates, texte « CLICK/attendre » à partir de l'heure client indicative ; **pas d'horloge serveur exposée**, donc timing à valider en jeu. Aucun clic automatique. |
| Teleport Maze | Odin Fabric 0.3.6 `TPMazeSolver` | `src/teleport_maze.rs` | Les 30 pads sont vérifiés dans la salle. Les téléportations serveur fournissent la position et le regard ; la direction filtre les candidats, et le tracer vise un pad non visité du groupe. Aucun paquet n’est envoyé. |

La question « How many Fairy Souls are there in Dungeon Hub? » ne déclenche
plus une sortie des Catacombes : une réplique qui mentionne cette zone ne
vaut pas une annonce de changement de zone.

Les interrupteurs dédiés sont lus dans `puzzle_solvers` dans
`data/skyblock_core/config.json` :

```json
"puzzle_solvers": {
  "blaze": true,
  "three_weirdos": true,
  "tic_tac_toe": true,
  "boulder": true,
  "creeper_beams": true,
  "quiz": true,
  "ice_fill": true,
  "ice_path": false,
  "water_board": true,
  "teleport_maze": true
}
```

Comme les autres options, ils sont lus une fois au chargement initial et
exigent un rechargement du mod pour changer. Les tests hors jeu couvrent
l'extraction du HP maximal Blaze, les deux tris, le parsing PNJ, la
classification exacte des messages, la géométrie des quatre rotations, les
états d'inférence et l'invalidation, la grille Boulder (ordre, air/cave/void,
lecture manquante), la recherche et la rotation des étapes Boulder, la
consommation du premier clic correspondant, la validation des extrémités
Creeper Beams, les couleurs cycliques, la rotation, le coffre qui supprime le
rendu, l'invalidation de portée et le refus des états Tic-Tac-Toe ambigus
ou incomplets. Ces tests ne remplacent pas une validation en jeu des
libellés, positions, identifiants de blocs, clics Boulder, changements
Creeper Beams et alignement visuel des boîtes.

## Validation still required

### Reprise du 15 décembre — corrections hors jeu, validation en donjon requise

#### Suite : carte HUD et limites du prébuild

**Rectificatif après compilation du prébuild officiel :**
`LevelRef::map_data(host, id)` fonctionne côté client ; les affirmations
précédentes selon lesquelles *aucun pixel de carte* n'était exposé sont
incorrectes. Le bloc « grille stable » ci-dessous décrit **le build antérieur
872e0b67**, pas le rendu des vrais pixels. L’API publique ne reliait pas
les ItemFrames à leurs MapIds ; le port Tic-Tac-Toe ultérieur utilise
l’observateur natif décrit plus haut.

**Correctifs suite aux essais utilisateur (journal actif vers 23:36) :**
`DungeonMap.extractRenderState` de Skyblocker lit la carte `filled_map` au
slot 8 et retombe sur l'id 1024. Horizon 7ec3f5b expose
`PlayerRef::inventory` (stacks non vides **sans indices de slots**) et
`LevelRef::map_data` (vrais 128×128 `MapState.colors`, centre et échelle ;
**pas** de décorations). Le rendu HUD lit donc l'id 1024 en priorité, sinon
l'unique id lisible de carte remplie ; il cache les runs horizontaux de pixels
colorés avec la palette `MAP_COLORS` de Horizon/vanilla et ne dessine **aucune
fausse grille** si la carte n'a pas été reçue. Les joueurs sont positionnés
depuis leurs coordonnées monde et le centre/échelle de la carte, sous réserve
que ces métadonnées coïncident avec la projection Hypixel. Test visuel en run
indispensable (en particulier résolution et fréquence de rafraîchissement).
Le HUD entier reste conditionné à `in_catacombs`, donc absent au Dungeon Hub.

**Essai du 16 décembre :** `logs/2026-12-15-7.log.gz` confirme que Mort
annonce la carte dans plusieurs runs, mais signale aussi plusieurs fois
« Inventory full » et « You don't have enough space ... pick up this item ».
Cela rend une carte absente de l'inventaire plausible, sans prouver que
l'objet refusé est cette carte. Les dumps `U` jusqu'à 00:00 n'incluaient
aucune sonde des données de carte, donc on ne peut pas attribuer leur absence
au prébuild. `write_room_debug` rapporte désormais la présence des stacks,
les IDs des `filled_map`, l'ID choisi et la longueur des pixels disponibles
via `LevelRef::map_data` (aussi pour 1024 si distinct). Lorsqu'aucun pixel
n'est disponible, le HUD montre un **plan local reconstruit**, clairement
étiqueté, avec les seules salles observées et la position du joueur dans
sa salle ; il ne prétend pas restituer la carte Hypixel. Un nouvel essai
en donjon avec une place libre dans l'inventaire et une pression sur `U`
permettra de distinguer carte non ramassée, ID erroné et données non reçues.
`cargo fmt`, 50 tests, `tools/test_geometry.sh`, `git diff --check` et
`native-build` officiel passent ; build `native-7ec3f5b-ed673449b7e1`
sélectionné, rendu non encore observé en jeu.

**Nouveau dump `U` à 00:03:36 et 00:03:42 :** l'inventaire contient
31 stacks, dont une `filled_map` **ID 1024**, mais
`LevelRef::map_data(host, 1024)` renvoie encore `None` dans les deux cas.
La théorie « carte non ramassée » est donc réfutée pour cette tentative.
Le mod sonde déjà l'ID toutes les 300 ms pendant les Catacombes ; attendre
l'ouverture de la première porte ne peut pas, seul, corriger cette absence
persistante. Skyblocker utilise lui aussi l'ID du slot 8 ou 1024 par défaut.
Le hook client compte maintenant les paquets `map_item_data` (métadonnées
seulement, sans corps exposé par le SDK) et inscrit ce compteur au prochain
dump `U` : zéro signifie qu'aucune mise à jour de carte n'a été vue ; un
compteur non nul avec `selected_pixels=None` pointerait plutôt vers la
réception / le stockage côté Horizon. Ne pas inventer les pixels manquants ;
le plan local reste le fallback visuellement explicite.
Après correction Quiz et ajout du compteur de paquets : `cargo fmt`,
51 tests, `tools/test_geometry.sh`, `git diff --check` et compilation
contre le prébuild officiel réussis ; `native-7ec3f5b-a3482966b608`
sélectionné. Nouveau test en jeu nécessaire pour les deux fonctionnalités.

**Dumps `U` du 16 décembre 00:09:25–00:09:26 :** `inventory_stacks=Some(31)`,
`filled_map_ids=Some([Some(1024)])`, `selected_pixels=None` et
`map_packets_seen` passe de 70 à 77. Une capture du même moment montre
pourtant la carte du donjon **complète et cochée tenue en main** alors que le
HUD affiche « Plan local (carte absente) ». Les paquets arrivent donc, mais
`LevelRef::map_data(1024)` ne les restitue pas. Pour trancher, un appui
manuel sur `U` échantillonne maintenant une liste bornée d'IDs (0..=127,
1000..=1050, 2048..=2064) et inscrit
`other_map_ids_nonzero_pixels=[(id, pixels_non_nuls)]` ; le dump sépare aussi
`map_packets_seen` (session) de `while_in_catacombs`. Aucun autre ID n'est
substitué à 1024 : si un ID voisin porte les pixels, il faudra d'abord
expliquer pourquoi Skyblocker lit bien 1024 avant de changer la source.

**Reprise du 16 décembre — niveau de lecture de la carte :**
le code moteur `level_map_data` refuse un handle périmé ou une dimension
différente de `native_level_key`. La minimap demandait systématiquement
`host.level("minecraft:overworld")`. Elle résout maintenant le niveau via
`host.local_player().level(host)` à chaque rafraîchissement ; côté client,
`player_dimension_key` utilise précisément `native_level_key` et
`player_level` fournit la génération courante. L'ID choisi ne change pas.
Ce changement élimine une hypothèse inutile, mais **ne prouve pas encore**
que le garde était la cause des lectures `None`.

Le dump manuel `U` ajoute `dungeon_map_levels` : dimension fournie par
`host.dimension()`, handles et noms des dimensions du scan, du joueur et
de `host.level(host.dimension())`, longueur des pixels accessibles par
chaque voie et nombre de pixels non nuls via le joueur. Attention :
`host.dimension()` repose sur `self.dim.id()` dans ce prébuild et n'est
donc pas une preuve indépendante de la clé réelle du niveau distant.
Le dump peut aussi fonctionner via le joueur si le handle « overworld »
est absent. Aucun pixel, paquet ou état de monde n'est modifié.

Compilation officielle vérifiée en environnement isolé :
`native-7ec3f5b-3c88bea3fb00`. Les 52 tests, `tools/test_geometry.sh`,
`cargo fmt` et `git diff --check` passent.
L'instance réelle reste inchangée sur `native-7ec3f5b-3984bef65ea4` ;
le nouveau build n'est **pas déployé** dans les données personnelles.
Validation en donjon toujours nécessaire, notamment pour la carte et
le masquage local de l'animation des portes. Les autres features restent
en attente de cette validation.

Le journal `room_debug.log` actif affiche `gates="023"` et `piston_head` aux
sondes pattern : les positions sont dans la salle, mais les blocs changent
pendant l'animation. Water Board sonde désormais aussi la région Skyblocker
`findVariant` `(x=14..16,y=77..78,z=26..27)` et n'accepte qu'une paire
unique compatible avec le pattern exact. Une solution initialement vérifiée
est conservée jusqu'au changement de salle/portée, sans rescanner après
activation des pistons. Comparaison directe des `watertimes.json` Skyblocker
et `water_solutions.json` NoammAddons : **10 combinaisons divergent** ;
`skyblocker_water_override` utilise les valeurs Skyblocker pour celles-ci,
les autres se correspondent après renommage des leviers. Le chronométrage
`Instant` reste indicatif (pas d'horloge serveur exposée). Le dump `U`
inclut maintenant les 12 types de blocs de l'entrée et les sept leviers.

Pour les portes Wither/Blood, le scan des blocs y=70..72 à la jonction ignore
une porte dès que **deux blocs d'air consécutifs à hauteur des yeux** rendent
le passage visible, même si les blocs du haut subsistent pendant l'animation.
La présence des « chauves-souris » n'est jamais utilisée comme preuve
d'ouverture. Pas de modification des associations des mobs étoilés.
L'animation est en plus masquée **localement** : `render_living_pre` annule le
rendu d'une `minecraft:bat` située à moins de 3 blocs horizontaux et entre
`y-2` et `y+8` d'une porte Wither/Blood vérifiée dans les 4 dernières
secondes. L'entité n'est ni supprimée ni modifiée côté serveur, et les
chauves-souris secrètes loin des portes restent visibles.

Vérifications de ce correctif : `cargo fmt`, `cargo test` (50 tests),
`tools/test_geometry.sh`, `git diff --check` et
`horizon-launcher native-build ... --instance skyblock
--trust-native-code` réussis ; build `native-7ec3f5b-82e2c5bc7a19`
sélectionné. Aucun résultat visuel de ce **nouveau** build n'est encore
observé en jeu, notamment le rendu de la vraie carte et la séquence
Water Board après le démarrage de l'eau.

- Historique : le build `872e0b67` reconstruisait une grille stable à partir
  des salles reconnues ; elle a été remplacée par les pixels réellement reçus
  de la carte. Les décorations et les coches propres au rendu Skyblocker ne
  sont toujours pas exposées par `MapState`. Les portes spéciales ne sont
  suivies que pour la salle courante par `scan_doors`.
- Limite de ce snapshot, levée ensuite par le mixin : Skyblocker
  `TicTacToe.tick` obtient l'item de chaque `ItemFrame`, le `MapId`
  de la carte et `MapItemSavedData.colors[8256]` (114 X / 33 O). Le SDK
  **précompilé** du launcher 7ec3f5b ne fournit pas
  `EntityRef::item_frame_map_id`; le `ClientPacket` n'expose que l'identifiant
  de paquet et les octets de *custom payloads*, pas le contenu des paquets
  vanilla `map_item_data` / `set_entity_data`. Les noms/positions/types des
  ItemFrames ne prouvent pas X ou O. `level_map_data` fonctionne bien dans le
  prébuild officiel, **mais** sans l'ID propre à chaque ItemFrame ses pixels
  ne peuvent pas être associés aux cases du jeu ; `InsufficientEvidence`
  persiste.
- Vérification de cette suite : `cargo fmt`, 47 tests, `tools/test_geometry.sh`,
  `git diff --check` et compilation via le launcher **officiel**
  (`native-7ec3f5b-872e0b67bb93`, sélectionné pour `skyblock`) ; aucune
  observation visuelle de ce build en donjon n'est disponible ici. L'ordre des
  leviers, la détection des blocs aux coordonnées corrigées et les trois
  chemins Ice Fill doivent encore être vérifiés en jeu. Garder
  `docs/NEXT_ROADMAP.md` jusqu'à cette validation.

- **Quiz :** la réponse est toujours calculée dès le chat, mais les trois
  positions fixes NoammAddons ne sont plus projetées : dans le journal actif,
  elles sortaient de la salle après rotation. Cette étape décrivait le
  correctif antérieur ; voir la correction du 16 décembre ci-dessous.
- **Quiz, essai du 16 décembre :** les dumps `U` actifs (rotation 2, pivot
  `(-170,-74)`) montrent les choix observés aux centres
  `(-189.5,69.15,-79.5)` et `(-184.5,69.15,-82.5)` ; la rotation 1,
  pivot `(-42,-168)`, donnait `(-47.5,-147.5)` et `(-50.5,-152.5)`.
  Les positions **coin-relatives** Odin `(20,70,6)`, `(15,70,9)`,
  `(10,70,6)` se projettent sur les mêmes blocs pour les deux rotations,
  contrairement aux anciennes coordonnées Noamm centrées projetées
  directement. Le chat affecte immédiatement les trois positions après
  identification d'une réponse connue, avant le spawn ou le déplacement
  des ArmorStands ; le rescan préserve les boîtes pendant l'animation.
  Si la réponse ou la projection n'est pas confirmée, aucune boîte n'est
  affichée. Tests des quatre rotations et des deux séries géométriques ;
  validation visuelle sur ce nouveau build encore nécessaire.
- **Zone :** `Dungeon Hub` prime sur toute mention `Catacombs` dans le tab ;
  Catacombs demande une ligne de zone/run explicite ou des marqueurs de run
  (`Secrets Found:` / `Crypts:`). Le tab conserve ses lignes ; une zone
  hors donjon désactive maintenant un ancien run, de même qu'une perte du
  joueur local. Les données de run sont vidées par le reset existant au tick
  suivant. Les libellés exacts du tab sur entrée/transfert/reconnexion restent
  à capturer en jeu.
- **Ice Fill :** le dump `U` fournit désormais tailles/altitudes des
  composantes, checkpoints projetés et résultats bornés de chacune des trois
  recherches, pour distinguer `platform_components` de `path_search`.
  Aucun chemin partiel n'est affiché. **Water Board** : les blocs réels de la
  salle restent à mesurer avant tout changement des locals ; les lectures
  air/pierre actuelles ne justifient pas de modifier la rotation générale.
- **Tic-Tac-Toe / minimap (état antérieur corrigé ci-dessus) :** l'hypothèse
  initiale d'absence de pixels dans le SDK officiel était fausse :
  `LevelRef::map_data` compile et fournit les pixels d'une carte par son id.
  Le rendu a depuis été remplacé par la vraie carte ; TTT reste
  `InsufficientEvidence` car l'id des cartes des ItemFrames n'est pas exposé.
  Le moteur et son prébuild n'ont pas été modifiés.
- `cargo fmt`, 44 tests, `tools/test_geometry.sh`, `git diff --check` et
  `native-build` officiel passent (`native-7ec3f5b-24a6442006ba`).
  Cette compilation sélectionne un build, **ne prouve pas** son exécution
  ni le résultat visuel en jeu. Le dernier `run-records/*/launch.json`
  consulté pointe encore vers `native-7ec3f5b-209dc6df7f2f` (les deux
  précédents vers `nightly-2026-12-13-7ec3f5b`), pas vers ce nouveau build.
  `docs/NEXT_ROADMAP.md` est conservé.

- Diagnostic après le retour « aucune fonctionnalité visible » : le lancement
  22:44 utilisait bien `native-7ec3f5b-11daac2117d6`, la liste des mods
  indiquait `mod.skyblock_core:true`, et le chat enregistrait l'entrée en
  Catacombs ; aucune erreur de chargement explicite n'apparaît dans les logs.
  Un témoin HUD « SkyblockCore: hors donjon/Catacombs » (même hors donjon)
  et une ligne unique `skyblock_core: client_tick_post active` au premier tick
  sont maintenant intégrés au build de diagnostic
  `native-7ec3f5b-209dc6df7f2f`. Ils permettront de départager un hook
  inactif d'une reconnaissance de zone erronée au prochain lancement. Ce
  build n'est **pas encore confirmé visible en jeu**.
- **Feuille de route post-puzzles (validation en jeu reportée à la demande du
  joueur).** Lot A : `screen_render_post` lit exclusivement
  `ScreenView::title`, `ClientHost::screen_menu`, `MenuRef::slot/slot_kinds/
  slot_boxes`. Détection des six titres NoammAddons : Starts With (nom non
  enchanté), Select All Colors (identifiants de blocs et alias de colorants,
  gris clair distinct du gris, lime distinct du vert), Click in Order (plus
  petit nombre rouge restant), Correct All the Panes (rouge), Rubix (cycle
  NoammAddons rouge/orange/jaune/vert/bleu, neuf cases 12..32, minimum global
  de clics signés), Melody (boutons d'argile 16/25/34 uniquement si la note
  lime et le marqueur magenta ont la même colonne). Un titre inconnu, une
  grille Rubix incomplète ou des boîtes de slots absentes n'affichent rien.
  `dungeon_features.terminal_solvers` active ces rendus ; aucune interaction.
- Lot B : HUD des seuils de score 270/300 (valeur observée dans Tab, ou
  somme Skill/Explore/Speed/Bonus seulement si les quatre composantes sont
  présentes), annonce Watcher `BLOOD READY`, splits observés dans les messages
  des boss, Spirit Leap observé, cooldowns uniquement après un message de
  déclenchement. SkyHanni 9.8.0 indique Bonzo 6 min et Spirit Mask 30 s ;
  Phoenix utilise 60 s à confirmer en jeu. La durée du run commence au
  premier tick détecté comme Catacombs, pas au véritable message initial :
  elle peut donc sous-estimer un run rejoint en cours. Les premières
  répliques des boss ne prouvent pas nécessairement le début exact d'une
  phase ; les splits restent indicatifs.
- Lot C : la minimap de salles découvertes, portes et joueur, ainsi que les
  waypoints locaux et leur masquage après ramassage, existaient déjà ; leurs
  options sont maintenant explicites. Glow vert sur entités `minecraft:bat`
  en donjon et rose pour les noms Fel/Shadow Assassin visibles dans l'API.
  Les positions des joueurs suivis côté client dont le nom figure au Tab
  sont sondées chaque seconde et affichées en bleu sur la minimap. Le flux
  de noms/positions et la détection garantie des mobs invisibles restent à
  vérifier en jeu. **Filtrage du chat non ajouté** : la règle
  read-only impose `Flow::Continue` et interdit de supprimer des messages.
  Les anciennes commandes/shortcuts qui envoyaient du chat et les hooks de
  protection qui annulaient des entrées ont été désactivés pour cette règle.
  `docs/NEXT_ROADMAP.md` est conservé jusqu'à livraison et validation.

**Exception explicite demandée ensuite par l'utilisateur :** les cinq
raccourcis manuels `/trades`, `/stats`, `/loadout`, `/setspawn` et `/warp garden`
sont réenregistrés et leur touche envoie la commande correspondante dans le
chat. Cette exception ne s'étend ni aux solveurs ni aux interactions
automatiques : ils restent passifs. Les assignations persistées dans
`horizon-mods.txt` sont conservées (`grave.accent`, `caps.lock`, `z`, `period`,
`comma`) ; sur clavier AZERTY, les caractères affichés ne correspondent pas
nécessairement au nom `key.keyboard.*` dans les fichiers. En particulier
`options.txt` code « avancer » par `key.keyboard.w`, que le joueur voit comme
Z : ne pas déplacer `/loadout` sur ce code, qui entrerait en conflit.
`cargo fmt`, `cargo test` (50 tests), `git diff --check` et le `native-build`
officiel réussissent ; build `native-7ec3f5b-ba88442bbf4b` sélectionné pour
l'instance `skyblock`. Le déclenchement réel des touches attend un essai en jeu.
- Le prébuild officiel du launcher ne contient pas les extensions locales
  Horizon. Le `native-build` de l'utilisateur a échoué sur `E0599` avant
  correction. La compatibilité avec le prébuild est prioritaire : on ne
  demande aucune modification du moteur hors du mod. Les puzzles et les
  lots A/B/C attendent toujours une validation en jeu ; le statut des lots
  et leurs limites sont détaillés ci-dessus. `docs/NEXT_ROADMAP.md` reste
  conservé jusqu'à validation complète.
- Après retrait de la lecture des ItemFrames non exposée par le prébuild,
  `horizon-launcher native-build "$PWD" --instance skyblock --trust-native-code`
  a réussi (`exit status 0`, 6 s) : build
  `native-7ec3f5b-11daac2117d6` sélectionné pour l'instance `skyblock`.
  Les 42 tests et `tools/test_geometry.sh` passent ; Tic-Tac-Toe demeure
  `InsufficientEvidence` sur ce build.
- Audit préparatoire du lot A : l'instance PrismLauncher
  `SkyBlock Enhanced (Hypixel)` contient NoammAddons 1.3.7, Odin 0.3.6,
  Skyblocker 6.12.0-beta.2 et SkyHanni 9.8.0 (pas de JAR Skytils/NEU dans
  ce dossier). Le SDK fournit `ClientHost::screen_menu`, `MenuRef::slot`,
  `MenuRef::slot_boxes`, `ScreenView::title` et `screen_render_post` : des
  surlignages passifs des terminaux sont donc possibles sans `menu_click`.
  Les implémentations passives des lots A/B/C sont décrites ci-dessus.
- Vérifications proposées à l’époque pour la deuxième fournée :
  Boulder (grille lue, solution affichée, clic observé qui fait avancer
  l'étape suivante, quatre rotations, invalidation), Creeper Beams (paires
  `sea_lantern`, couleurs cycliques, traceurs, coffre de fin, polling sans
  surcharge `SLOW_PHASE`). Pour Tic-Tac-Toe, le port ultérieur doit s’abstenir
  seulement sans données fiables, hors tour du joueur ou après la fin de partie.
  La [checklist actuelle](NEXT_ROADMAP.md) couvre le build sélectionné.
- Odin 0.3.6 `WorldScan.scanRoom` obtains `RoomData.Companion.getRoomData(core)`
  and groups scanned tiles by the same `RoomData` in `dataToRoom`, then calls
  `DungeonRoom.addSegment`; it does **not** require an air junction. `MapScan`
  uses connected pixels from the dungeon map instead. Horizon's Rust scanner
  has neither Odin's `RoomData` object identity nor this verified map grid:
  the room-name/core table plus adjacent tile geometry is its documented
  equivalent. The X/Z midpoint in `junction_kind` is `(center_x(a)+center_x(b))/2`
  and `(center_z(a)+center_z(b))/2` respectively; no axis swap, but the
  old two-air-block rule was too permissive to identify a room.
- The waypoint import has **zero** waypoints for Entrance, Dragon, Fairy,
  Default, Higher Blaze, Teleport Maze, Creeper Beams, Boulder, Small Waterfall,
  and Dino Site. `NO_WAYPOINTS_FOR_ROOM` is distinct from a core-scan failure.
- Odin `assets/odin/rooms.json` from Odin-0.3.6.jar was compared offline with
  `data/skyblock_core/rooms.json`: **140 against 140, zero shape divergences**.
  Quartz Knight is `1x4` in both sources. Reproduce with
  `python3 tools/check_odin_shapes.py --odin-jar /path/to/Odin-0.3.6.jar`.
- No room-name/core/coordinate exceptions remain. The `WorldScan` identity
  grouping is approximated by adjacent tiles whose cores map to the same
  imported room data **and can fit the room's imported shape**. This prevents
  accepting an L layout as a `1x3`; `U` reports `SHAPE_CONFLICT` when it occurs.
  On a partial room (1+ known tiles), a **readable blue
  block** is accepted provisionally and reprobed as new tiles appear; only
  discovered tiles can show waypoints. `U` reports core identity and the
  Y69..73 junction column separately (the latter does not decide membership).
  Odin's map-connected pixels cannot be read with the verified Horizon API.
- `ROOM_VERDICT` is emitted only in the explicit `U` dump, not on room entry.
  Chest winner requires a unique positive chest-match score;
  ties or unloaded blocks without positive hits are marked unavailable.
- `SLOW_PHASE` accumulates occurrences over 4 ms by name and maximum duration
  in memory until `U`; room detection retries at most every 500 ms per unchanged
  tile, incomplete BFS adds at most two segments per pass and retries every
  400 ms, and entity/door refreshes occur at most every 250 ms.
  Source config `dungeon_features.{room_analysis,starred_mobs,secrets}` and
  `puzzle_solvers.{blaze,three_weirdos,tic_tac_toe,boulder,creeper_beams,quiz,ice_fill,ice_path,water_board,teleport_maze}`
  isolates those features; changes require a mod reload. Ice Path is disabled
  by default. Water Board remains visual-only because server-side lever timing
  is unavailable, while Teleport Maze uses server teleport packets and camera direction.
- Horizon's native build **requires** the manifest SDK path
  `.horizon/sdk/api/crates/horizon-mod-api` (`E_SDK_SOURCE` for any other path).
  `bash tools/test_geometry.sh` creates an ignored local link to the matching
  pinned source *workspace*, then runs Cargo tests; the manifest stays
  compatible with native-build.
- In game, confirm Slime and Archway chest matches, pivot positions and rendered
  waypoint placement for the newly selected multi-tile geometry.
- Compare `starred_armor_stands`, `mob_kind_candidates`,
  `intersecting_armorstand_candidates` and the nearest-mob distances with
  actual starred/unstarred mobs; confirm outline colors and that unrelated
  entities remain unaffected.
- Confirm Quartz Knight, Gravel, Layers, Mage, and the previous 14 passing
  rooms in game; check `SLOW_PHASE` for the real entry-time bottleneck.
  Offline tests and a successful native build are not in-game tests.

## Interface et options de donjon ajoutées

- **Terracotta Timer** remplace l'ancien HUD global de Sadan. Le port
  d'[OdinFabric 0.3.6](https://github.com/odtheking/OdinFabric/blob/833e0533ef9c47529b790612627a65618ebd5a58/src/main/kotlin/com/odtheking/odin/features/impl/boss/TerracottaTimer.kt)
  affiche un compte à rebours au centre de chaque nouveau pot de l'arène :
  15 s en F6, 12 s en M6, décrément de 0,05 s par ping serveur non nul,
  couleurs verte (> 5 s), or (> 2 s), rouge (sinon). Un pot déjà suivi ne
  redémarre jamais son compte à rebours.
- **SkyHanni Party Finder** reprend la classe sélectionnée depuis le slot 45
  de **Catacombs Gate**. Les groupes qui en ont besoin sont marqués en vert,
  après les avertissements d'inéligibilité, de carry et de groupe permanent/VC.
  Le tooltip distingue la classe sélectionnée des autres classes manquantes.
  `party_finder_classes.colored_class_level` reprend **Colored Class Level**
  de SkyHanni 9.8.0 : pseudo aqua, classe jaune et niveau coloré par tranches
  de cinq niveaux, avec rouge gras à partir de 50.
  Aucune action du Party Finder n'est déclenchée par le port.
- **Hide Lightning** dans `Visuals → Render Filters` filtre le rendu des
  éclairs et le flash du ciel, en plus des particules.

Validation de ce lot : 272 tests Rust réussis, deux ignorés ; le build natif
Linux isolé `native-7ec3f5b-fd48d84cb948` a réussi. Le comportement en partie
et les performances sous Windows restent à mesurer.

- `dungeon_hud` regroupe le panneau Score/Secrets/Devices/alertes/timers avec
  `enabled`, `x`, `y`, `scale`, l'affichage de phase boss et un interrupteur
  par ligne. La phase courante est issue des messages boss observés, jamais
  d'une action automatique.
- `dungeon_features.m7_dragons` reprend les coordonnées, le signal de flammes
  et l'ordre de priorité de [Wither Dragons dans OdinFabric 0.3.6](https://github.com/odtheking/OdinFabric/tree/833e0533ef9c47529b790612627a65618ebd5a58/src/main/kotlin/com/odtheking/odin/features/impl/boss).
  L'affichage M7 P5 comprend le décompte, les boîtes de spawn, le tracer
  prioritaire, le titre Minecraft avec son, les PV reçus du serveur, le
  contour et les annonces locales. Le décompte suit les pings non nuls,
  plafonné à 20 TPS pour les paquets reçus en rafale, et l'annonce de spawn
  attend le paquet d'apparition. Les records sont conservés par instance.
  Les dragons distants coexistent par identifiant : chacun réutilise le
  modèle Horizon et reçoit son propre contour et ses PV. La couleur vient
  de sa statue d'apparition ; les PV restent inconnus avant la métadonnée
  du serveur. Licence : `licenses/odin/`.
- `/pv [pseudo]` reprend le thème NEU de SkyBlockPv 1.10.1 : fenêtre floutée,
  onglets à icônes, menus de profil et de recherche, encadrés Info, Skills,
  Slayer et Essence et aperçu du skin en 3D. Les données publiques viennent
  de SkyProgression, sans clé personnelle. Le lien SkyCrypt reste disponible.
  Le portrait n'affiche pas l'armure du joueur distant et les pages dépourvues
  de données publiques (dont Museum) restent vides. Le résumé utilise la
  banque personnelle et coop, le Cookie Buff, la date de création, la moyenne
  des compétences et le K/D lorsqu'ils sont publics. La valeur marquée `~`
  couvre seulement les objets publics dont le prix est connu et les pièces
  visibles ; elle n'est pas le net worth complet de SkyBlockPv.
  Les pages de l'Ender Chest public sont découpées par 45 slots, comme dans
  `InventoryData` de SkyBlockPv ; la hotbar est sous l'inventaire principal.
  Les icônes connues réutilisent les modèles du catalogue Detexturify ;
  les têtes publiques utilisent leurs textures Minecraft et les infobulles
  conservent la mise en forme d'origine. Le Rift a son propre inventaire.
  Wardrobe et Equipment Sets lisent les ensembles de `loadout`, y compris
  l'équipement porté dans la colonne sélectionnée. Les catégories Combat
  donnent accès aux donjons, au bestiaire, à Crimson Isle et aux kills/morts.
  **Pets** reprend la grille NEU défilante et la fiche du pet sélectionné :
  XP, niveaux, progression, bonbons, objet tenu, skins et stats de
  l'infobulle suivent les données utilisées par SkyBlockPv 1.10.1.
  Les aperçus d'objets appliquent leur teinte d'armure NBT et la texture des
  objets Dye lorsqu'elle est connue.
  Collections affiche les catégories et la progression à partir des seuils
  publics Hypixel, pour l'ensemble de la coop, ainsi que les rangs de minions
  craftés. Catacombs réutilise la table XP de la référence et le tooltip
  Net Worth détaille les sources chiffrées, notamment les pets et les sacks.
  Le nouveau lot aligne les panneaux du Général sur la capture NEU, affiche
  la grille des meilleurs temps et scores des donjons, les catégories de
  Bestiary, les templates de Loadout et les grilles HotM/HotF par préréglage.
  Fishing sépare les prises par rareté et les objectifs Trophy Frog ; Chocolate
  Factory affiche les employés, les améliorations et les lapins de factions.
  Le Rift présente ses Timecharms et leur date de découverte quand elle est
  publique. Les pages dépendant d'un endpoint Garden, Museum ou Status
  absent du service public restent incomplètes. L'onglet Général affiche le
  meilleur Magical Power public. Combat affiche les compteurs d'étage, même
  lorsque le JSON les encode comme des décimaux entiers. Mining comporte
  l'équipement public par catégorie et les compteurs Glacite. Les infobulles
  de `/pv` et de l'inventaire local partagent les tiers d'enchantements sans
  italique.
- **Ice Fill et Three Weirdos** : chaque grille lisible d'Ice Fill est résolue
  indépendamment ; une grille bloquée ou non chargée ne masque plus les autres.
  Sans repère d'orientation, deux paliers d'ice concordants sont nécessaires
  pour accepter un seul angle. Three Weirdos conserve les répliques par PNJ
  et réessaie l'association avec un coffre chargé dans la même salle ; les
  entités dupliquées qui désignent le même bloc ne bloquent plus l'indice.
- **Chat et party** : Ctrl+F réutilise la recherche native Horizon et restaure
  le brouillon. La capacité de session par défaut est 10 000. Le panneau de
  party se base sur le roster confirmé par le serveur ; les commandes de
  gestion partent uniquement après clic dans le chat, avec confirmation pour
  Kick et Disband. Chat, panneau de party, `/pv`, stockage et éléments SkySoft
  ont leurs réglages dans F8.
- **Validation de ce lot** : 290 tests Rust réussis, deux ignorés, et sept
  tests Python réussis. Build natif Linux `native-7ec3f5b-569609da5870` :
  en client isolé, Ctrl+F filtre les messages et restaure le brouillon,
  l'historique conserve 1 200 messages avec la limite de test, et les quatre
  actions du panneau de party envoient les commandes attendues. La
  compilation de contrôle pour la cible Windows MSVC est passée ; aucun
  client Windows ni parcours Hypixel n'a été testé pour ce lot.
- **Stockage** : le placement de l'inventaire inférieur et de la barre rapide
  suit celui de `LiveSlotPlacer` d'Enhanced Storage 2.0.0. Les clics manuels
  ciblent les slots du menu serveur courant, jamais une page mise en cache.
  La souris passe directement par le hook conteneur mutable. Le rendu
  partage un instantané des slots, décode les cartes visibles à la demande
  et diffère la sauvegarde jusqu'à la sortie du stockage.
- **SkySoft Server Info / Local Clock** reprend l'affichage FPS, ping, TPS
  et heure locale à côté de la hotbar. F8 expose les interrupteurs et les
  positions. Le ping est un aller-retour de diagnostic, plafonné à une
  requête par seconde ; les TPS proviennent des mises à jour d'heure serveur.
- **Croesus** surligne la meilleure estimation lorsque le coût d'ouverture
  est connu, même si des récompenses n'ont pas de prix. `~` signale une
  estimation incomplète ; `--` signifie que le coût n'a pas été reconnu.
- `dungeon_map.enabled` et `dungeon_map.background_blur` complètent les
  interrupteurs de la carte Skyblocker ; la valeur par défaut reste
  `background_blur=false`, comme la configuration active de l'instance.
- `dungeon_features.fairy_entrance` surligne en rose l'entrée d'une salle
  Fairy voisine uniquement pendant le Blood Camp, après identification de son
  core réel. Le marquage disparaît dès que la salle courante devient Fairy.
- Ces rendus utilisent uniquement les lectures d'entités/blocs existantes :
  aucun clic, déplacement, paquet ou interaction serveur n'est ajouté.
- `boss_overlays` ajoute les boîtes, titres, santé et tracers passifs pour
  Professor, Livid, Maxor, Storm, Goldor, Necron et Wither King quand leur
  entité expose un nom dans Horizon. L'overlay reste désactivable séparément.

## Terminal, Party HUD et aperçus d'aptitudes — 22 décembre

- **Odin** : l'échelle effective s'applique lors de la réinitialisation du
  batch de rendu et à la conversion du pointeur. Les cases 16×16 sont
  définies par rapport au coffre affiché et servent également aux clics.
  **Custom Terminal Interface** masque les raccourcis d'inventaire au rendu
  et sur la pression/relâche de la souris. L'échelle enregistrée de Minecraft
  ne change pas.
- **Party HUD (NoammAddons 1.3.7-legit)** : titre `Party` rose et gras,
  colonne de glyphes or/jaune/gris, préfixes de rang du chat, points de
  connexion et invitations en attente. L'espacement est de 9 px, plus 2 px
  après le titre. Les commandes manuelles de SkyCore restent dans le chat.
  Le HUD des membres ne reproduit pas toutes les commandes du module distinct
  `Party Helper` de NoammAddons.
- **Etherwarp (NoammAddons)** : aperçu passif du premier bloc visé et
  vérification de l'espace au-dessus, jusqu'à 57 blocs plus les tuners.
  AOTE/AOTV requièrent un Etherwarp Merger et l'accroupissement ; le Conduit
  se suffit à lui-même. Horizon utilise les boîtes de collision du bloc
  et un contour bleu/rouge.
- **Gyro Wand (Odin Fabric 0.3.6)** : recherche jusqu'à 25 blocs et cylindre
  violet de rayon 10 blocs, 0,3 bloc de haut et 64 segments. Le rouge suit
  une rafale Witch observée et le délai de base de 30 s. La réduction selon
  la composition de classes du donjon n'est pas reprise.
- **Validation** : 291 tests Rust réussis, deux ignorés ; `cargo check`
  Windows MSVC réussi. En client natif Linux isolé, le clic manuel atteint
  la case colorée en ODIN avec GUI 2 et GUI 3, et en CUSTOM_GUI avec GUI 2.
  Le bouton témoin est visible dans un coffre ordinaire et absent du
  terminal custom ; son ancien emplacement ne déclenche aucune commande.
  Le HUD de party et les aperçus Etherwarp/Gyro ont été vus avec les données
  de test. Les actions manuelles du panneau et leurs confirmations ont
  été vérifiées dans le chat. Ces essais n'utilisent pas Hypixel.

### Référence Prism corrigée : SkySoft Party Display

L'option active dans Prism est `gui.information.partyDisplay` de SkySoft
0.1.33. Le `Party HUD` de NoammAddons est désactivé dans ce preset. Le port
utilise la disposition transparente et centrée de SkySoft (10 px du bord
droit, 47 px du haut), les visages 8×8 et les lignes espacées de 11 px.
Dans l'inventaire, la ligne d'un membre actif ouvre son panneau latéral.
Le chef peut transférer le groupe ou exclure un membre ; les actions
affichent **Cancel / Confirm**, comme le départ et la dissolution en bas.
Le roster reste confirmé via le chat du serveur. L'édition utilise les
marges F8 ; Horizon réutilise son cache de têtes et son résolveur de
profils pour les joueurs absents de la liste Tab. Les checkmarks « Loot share
secured! » sont disponibles en option, désactivée comme le module Diana
dans le preset. Le panneau et les confirmations reprennent le fondu de
160 ms et les joueurs qui quittent le groupe s'estompent en 750 ms. La
liste d'objets descend sous le panneau quand les deux sont visibles.
Les marqueurs de spawner Diana ne sont pas repris.

Etherwarp affiche un bloc plein translucide : bleu pour une destination
possible dans la portée, rouge pour une cible chargée trop éloignée ou
sans espace d'arrivée. La recherche d'une cible rouge est bornée à 128
blocs et s'arrête aux données non chargées.

Les essais en client Horizon Linux isolé couvrent la présence du panneau
dans l'inventaire, les quatre commandes, l'annulation, la vérification des
droits, et le repositionnement du panneau latéral à l'échelle 3. Les
captures Etherwarp couvrent un bloc valide, un bloc obstrué et un bloc
hors portée. Le cercle Gyro a aussi été vérifié sur cette scène. La
parité pixel par pixel avec Prism n'a pas été mesurée.

### Raccourcis Noamm et Party Finder Helper

- **Party Chat Shortcuts** : `!f0`–`!f7`, `!m1`–`!m7`, `!t1`–`!t5`,
  `!w`/`!warp`, `!inv`, `!k`/`!kick`, `!pt`/`!ptme`, `!ai`, `!fps`,
  `!ping`, `!tps`, `!time` et `!coords` en option locale. Les alias de
  réinvitation et downtime existants restent dans leurs réglages dédiés.
  Les actions vérifient le roster confirmé et les droits locaux ; les
  requêtes de gestion des autres membres sont désactivées par défaut.
- **Party Finder Helper** : panneau en haut à droite, sous le Party Display
  s'il est visible. Il affiche la dernière arrivée confirmée par le chat
  et les stats déjà récupérées par Odin. Dans la liste du Finder, il affiche
  le nombre d'annonces visibles et les groupes qui manquent de la classe
  sélectionnée lorsque le lore l'établit. Réglages dans F8 → Party & Masks.
- **Déplacement des HUD** : **Move Party HUD** et **Move Finder HUD** ouvrent
  l'éditeur F8 même sans groupe ou menu actif. Le glisser-déposer sauvegarde
  des positions indépendantes ; les marges existantes règlent le placement
  par défaut. Les clics du Party Display suivent sa nouvelle position.
