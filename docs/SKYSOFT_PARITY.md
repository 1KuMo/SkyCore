# Skysoft personnel — audit et début du port, 19 décembre 2026

## Statut : **incomplet, expérimental, activé à la demande de l'utilisateur**

La demande est **toutes les fonctionnalités personnellement activées,
à l'identique**, pas des HUD de remplacement approximatifs. Ce travail
n'atteint pas encore cet objectif. Ne pas annoncer une migration complète,
ni une identité pixel à pixel.

Les interrupteurs racine `enabled` et `petEnabled` de
`data/skyblock_core/skysoft_hud.json` sont maintenant **true**, à la demande
explicite de l'utilisateur pour essayer le port. Cela ne vaut pas validation
de parité complète. Les interrupteurs d'origine sous `playerHud` et
`petDisplay` ne sont pas modifiés. Les mentions « désactivé » dans les
comptes rendus des passes précédentes décrivent leur état à cette date.
Un override éventuel d'instance utilise `skyblock_core/skysoft_hud.json`,
prioritaire sur les valeurs embarquées, chargé au démarrage.

## Placement SkySoft dans l'éditeur F8 existant

- Deux catégories ajoutées : **SkySoft Inventory** (Hotbar, Armor, Item Name)
  et **SkySoft Resources** (Health, Mana, Experience, Speed, Pet).
  **Shift + molette** fait défiler les catégories horizontalement.
- Déplier un élément, puis **Move / Resize** ouvre le même éditeur que la map,
  isolé sur cet élément pour éviter les sélections ambiguës. Le crayon conserve
  l'édition de tous les éléments, y compris les anciens HUD.
- Glisser pour déplacer, molette pour l'échelle, **S** pour l'aimantation,
  **Échap** pour revenir. Aperçu appliqué sans redémarrage ; sauvegarde au
  relâchement dans `skyblock_core/config.json` → `skysoft_layout`.
  Les positions d'origine et les autres réglages SkySoft restent intacts.
- Les dimensions réelles du rendu alimentent les zones de sélection ;
  valeurs de repli si un pet, une ressource ou un nom d'objet est absent.
  Les positions modifiées sont des coordonnées GUI absolues, l'échelle un
  multiplicateur de l'échelle importée. Pas encore d'ancrage adaptatif des
  positions personnalisées lors d'un changement de résolution.
- Correction d'un défaut préexistant constaté dans les captures : les poses
  `gui_paint` ne persistent pas entre appels. `skysoft_hud_draw.rs` applique
  désormais le même placement aux rectangles, piles d'objets, textes et cœurs ;
  chaque extraction reçoit une pose complète et équilibrée.
- Build isolé **`native-7ec3f5b-2e0793c42c37`**, parcours
  `--skysoft-layout --settings --chat-tabs` vert :
  dans un environnement isolé. Déplacement/redimensionnement des
  huit éléments via leurs catégories, conservation des champs inconnus,
  réouverture et non-régression map/chat vérifiés. Le test cherche aussi la
  bordure cyan de la vraie hotbar dans sa nouvelle région, et son absence
  dans l'ancienne ; pas seulement les changements de JSON.
- Captures inspectées : catégories, cadre hotbar aligné sur le rendu, cœurs
  déplacés, HUD final. **184 tests Rust réussis, 1 ignoré ; 5 Python réussis**,
  `py_compile` et `git diff --check` verts. Les chiffres santé/mana du serveur
  de test restent inconnus (pas d'invention de statistiques).

## Ajustement demandé : statistiques serveur et cœurs

- Les statistiques HP, défense, mana, overflow et vitalité de l'action bar
  serveur sont retirées lorsque le HUD SkySoft est actif et prêt. Les
  observateurs passifs continuent de recevoir l'original **avant** filtrage,
  notamment les valeurs des barres et les secrets de donjon.
- `skysoft_actionbar.rs` conserve les composants/styles du texte utile
  restant (capacité, skill, secrets). Il ne remplace pas arbitrairement une
  traduction ou un composant dynamique par du texte aplati. Une action bar
  entièrement composée de statistiques devient vide, pour effacer les anciens
  chiffres plutôt que laisser leur affichage expirer.
- Pas de second compteur HP ajouté : le texte existant a maintenant son propre
  élément **F8 → SkySoft Resources → HP Text → Move / Resize**.
  Les cœurs et leur texte peuvent donc être placés séparément ; le mana existant
  reste au-dessus de sa barre.
- En mode **VANILLA** (le preset Prism), `VanillaCustomBarDisplay` et
  `CustomBarTextElement` utilisent la hauteur des rangées de cœurs, absorption
  comprise. Le texte rouge bordé de noir affiche directement les HP reçus
  dans l'action bar ; il remonte quand une rangée s'ajoute et redescend quand
  elle disparaît. Les positions F8 restent les ancres de la première rangée.
- Le réglage personnel `gui.vanillaUi.isHeartBobbingDisabled=true` correspond à
  `HeartBobbing` / `HeartLayoutMixin` : suppression des décalages de régénération
  et de faible santé, conservation des sprites, du clignotement et des rangées.
  Port sur les vrais sprites capturés, sans toucher à la santé serveur ni aux
  autres rangées du HUD. Interrupteur **Steady Hearts** actif par défaut dans F8
  (`skysoft_hearts.stop_bobbing` dans la config principale).
  `areAbsorptionHeartsMerged=false` a été vérifié ; cette option n'est pas activée.
- Build **`native-7ec3f5b-5a96c1db8a1d`**, parcours combiné vert :
  dans un environnement isolé. Neuf placements indépendants,
  chiffres serveur masqués, texte utile conservé et chiffres HP/mana encore
  alimentés. Avec régénération réelle : pixels des dix cœurs alignés lorsque
  l'option est active, mouvement observé après désactivation F8, puis alignement
  rétabli après réactivation, sans redémarrage.
- **186 tests Rust réussis, 1 ignoré ; 5 Python réussis**, `py_compile` et
  `git diff --check` verts. Les captures HP/mana, action bar et cœurs ont été
  inspectées. Non-régression map, réglages et onglets chat incluse.

## Référence réellement consultée

- Instance Prism : `SkyBlock Enhanced (Hypixel)/minecraft`.
- Configuration : `config/skysoft/skysoft.json`, migration **27**.
- JAR : `mods/Skysoft-0.1.33-mc26.2.jar`, décompilé avec CFR **0.152**.
- Les instances FPS Modpack (0.1.26) et SkyBlock Enhanced (0.1.32)
  ne sont pas mélangées à cette référence.
- Extraction de travail conservée hors dépôt.
- Aucune lecture des tokens Spotify ni import du stockage de profils Skysoft.
  La configuration OAuth n'est pas transférée.
- Attribution et licences : `licenses/skysoft/NOTICE.md`.

Import reproductible et non destructif :

```sh
python3 tools/import_skysoft_hud.py \
  "$REFERENCE_INSTANCE/config/skysoft/skysoft.json" \
  --jar "$REFERENCE_INSTANCE/mods/Skysoft-0.1.33-mc26.2.jar"
```

Le JSON importé conserve noms, modes, couleurs Softconfig, dimensions, positions,
échelles et ancrages d'objet. `enabledFeatures` liste les **39 gates actifs**
(dont les sous-composants du pet). `activeBooleanOptions` complète cet inventaire
avec les réglages booléens actifs hors modules `enabled`. Un réglage `true`
sous une fonctionnalité désactivée n'est pas présenté comme actif.

## Travail codé, pas encore validé visuellement

`src/skysoft_hud.rs` adapte directement les classes indiquées dans le NOTICE :

- Hotbar : grille 9×1, panneau 166×22, cases 18×18, marge 2,
  couleurs personnelles, coins arrondis, sélection cyan de la référence,
  compte d'objet rose et ombré.
- Armure : grille 1×4, panneau 22×76, ordre casque → bottes,
  `(x=-6,y=-5,scale=1.1)`, ancrages END/END.
- Mana : CUSTOM, icône stat serveur, géométrie 81 px lorsque Inventory HUD
  est actif, chiffres indépendants, remplissage glossy, capacité d'overflow.
- XP : CUSTOM, dimensions personnelles `widthOffset=-18,heightOffset=-2`,
  niveau/progrès lus dans le client, pas un compteur SkyBlock inventé.
- Vie : VANILLA, copie des **vrais sprites** préparés par Horizon, repositionnés
  au lieu d'un dessin approximatif des cœurs.
- Défense/air/vitalité : HIDDEN dans le profil lu. Le code courant ne prétend
  pas prendre en charge les autres modes de ces éléments.
- Vitesse et nom de l'objet sélectionné : premiers chemins de rendu présents.
- Réservation verticale Inventory HUD **62 px** conservée ; les offsets
  positifs avec ancrage END ne doivent pas être arbitrairement inversés.
- Snapshots d'inventaire client via `src/mixins/skysoft_snapshot.rs`,
  au plus 20/s, scope `LevelRef`, expiration 500 ms, reset hors SkyBlock.
  Ne pas revenir à `PlayerRef::inventory_slots`, qui refuse le client distant.
- Observation des sprites via `src/mixins/skysoft_hearts.rs`, même frame
  avant la couche `player_health`. Pas de changement d'inventaire, de
  santé, de physique, de clic ou de paquet.
- Pas de masquage vanilla si le remplacement n'a pas de snapshot récent.

### Suite du port pet : lecture, XP et rendu, après F8

- `src/skysoft_pet.rs` lit le widget **Pet:** dans l'ordre réel du Tab.
  Le nom conserve niveau, rareté héritée des composants et marqueur de skin ;
  les composants de texte d'origine sont conservés sans les aplatir pour le rendu.
- Les lectures absent/incomplète/ambiguë et **No pet selected** sont distinctes.
  Un retrait ou une lecture incomplète invalide immédiatement l'observation
  précédente ; les snapshots expirent après 500 ms et le changement de `LevelRef`
  réinitialise le tracker.
- L'XP du widget est **l'XP dans le niveau courant**, pas l'XP totale.
  Les suffixes `k`/`M` restent explicitement marqués comme arrondis.
  Ils ne sont jamais transformés silencieusement en XP exacte.
- `data/skyblock_core/skysoft_pet_constants.json` contient les tables publiques
  exactes du JAR, avec provenance et empreinte de la ressource. Import :

  ```sh
  python3 tools/import_skysoft_pet.py --jar /CHEMIN/Skysoft-0.1.33-mc26.2.jar
  ```

- Les conversions reprennent les offsets de rareté, l'exception Bingo et les
  niveaux supplémentaires des dragons. Une espèce inconnue, un niveau incohérent
  ou une lecture transitoire impossible ne reçoit pas une courbe de remplacement.
  `MAX LEVEL` sans overflow ne produit pas une XP totale inventée.
- La lecture est branchée au tick uniquement si le prototype ou le pet autonome
  est activé ; aucune lecture supplémentaire du Tab avec les deux désactivés.
  Aucune API de compte, aucun stockage de profils Skysoft et aucun paquet sortant.
- `src/skysoft_pet_render.rs` rend maintenant les vrais modèles de têtes,
  l'objet tenu en bottom-right, le fond circulaire et les trois lignes du profil
  importé, à gauche et centrées. Position/échelle/ancrages viennent de Skysoft.
  Les modèles et animations sont importés du même JAR dans
  `data/skyblock_core/skysoft_pet_visuals.json`, pas inventés.
- Le symbole `✦` ne suffit pas à identifier une skin. Le lecteur du menu Pets
  exige une entrée **Click to despawn**, nom/niveau/rareté/marqueur compatibles
  et XP exacte compatible quand disponible. Une lecture ambiguë est refusée.
  Sans résolution, un avertissement remplace l'icône : pas de pet générique.
  Les animations utilisent les textures et durées de frames du JAR.
- Les messages système Autopet/summon invalident l'ancien pet. Pendant cinq
  secondes, un widget contradictoire ne peut pas rétablir cet ancien pet.
- **Activation autonome : F8 → HUD & Layout → SkySoft Pet**.
  Le réglage `/skysoft_pet/enabled` est appliqué en direct, sans activer la
  hotbar ni les barres expérimentales. Il est désactivé par défaut.
  L'override avancé `petEnabled` de `skysoft_hud.json` reste également possible.
- Restent à comparer au client Java : rendu haute qualité des items à échelle
  fractionnaire, rasterisation/feather du cercle, transitions XP et cas de
  changement de profil. Le cache UUID persistant complet n'est pas porté.
  Les modes non activés dans le profil importé (rings, exp-share, rotations)
  ne sont pas annoncés comme pris en charge.
- Validation unitaire : **159 tests Rust réussis, 1 oracle Stella ignoré par défaut**,
  **5 tests Python réussis**. Les sept nouveaux tests Rust couvrent observations
  complètes/incomplètes, héritage de rareté, skins, retraits, expiration, XP
  exacte/arrondie et courbes spéciales. Build natif isolé réussi :
  `native-7ec3f5b-8c441c46805a` pour la première étape données.
  Parcours graphique du renderer : `tools/test_terminal_survival.py --pet`.

### Compactage chat SkySoft — validé visuellement

`src/chat_compaction.rs` et le mixin `src/mixins/chat_compaction.rs` adaptent
`com.skysoft.features.chat.ChatCompactor` et les portions compactage de
`com.skysoft.mixin.ChatComponentMixin` dans le renderer Horizon
(`Chat::push_message`, HEAD) :

- La clé de regroupement est sérialisée depuis les spans rendus (`Text.rendered.spans`)
  en ignorant la provenance : ordre des clés JSON sans effet, styles, événements
  de clic/survol, objets inline, insertion et polices normalisés récursivement.
  Deux composants visuellement identiques fusionnent ; deux styles ou événements
  différents restent deux lignes distinctes.
- Un message répété voisin dans la fenêtre **≤ 5 messages intermédiaires et
  ≤ 60 secondes** retire la ligne précédemment affichée dans l'historique par
  identité (`LineId`: tick d'ajout, buffer de spans, source retenue), puis le
  message entrant reçoit le suffixe gris ` (N)` (sans `x`, conformément au JAR)
  et conserve tous ses styles, événements, tag et signature d'origine. Le tampon
  de spans étant reconstruit par l'ajout du suffixe, l'identité finale est
  enregistrée après l'ajout (`identify`).
- Les lignes enveloppées retirées sont calculées à partir de `wrapped` et de
  l'offset recalculé après chaque retrait séquentiel ; un message masqué par la
  recherche (`wrapped = 0`) reste suivi sans casser les offsets.
- Les **divider blocks** reprennent `trackDividerBlock` : est divider un texte
  débarrassé des codes legacy, long de **> 5** caractères et composé uniquement
  de `-`, `=` ou `▬` (`U+25AC`). Le premier divider ouvre un bloc, les messages
  suivants y adhèrent, un second divider dans les **5 s** attache le divider
  d'ouverture au premier message et le divider de fermeture au dernier, puis
  ferme le bloc. Un divider n'entre jamais dans la table des compteurs et
  n'affiche jamais de compteur. Quand le message porteur se répète, le divider
  attaché est retiré avec lui. Des jetons de génération empêchent un ancien
  bloc d'attacher un divider à une entrée recréée après purge/éviction.
- Un message non affiché par `chat.shows(source)` n'est jamais compté. Le
  compactage ne remplace pas `push_message` et ne réinjecte pas de ligne
  synthétique : les parseurs passifs et les consommateurs d'événements chat
  continuent de recevoir chaque message entrant. Le compteur est réinitialisé
  au changement de `LevelRef` (`clear_chat_compaction`).
- Choix de portée : ce compactage s'applique indépendamment du gate
  `skysoft_hud.json:enabled=false`, car c'est une fonctionnalité chat activée
  dans le profil importé et testée via `--settings` sans fichier de HUD.

Validation : **168 tests Rust réussis, 1 oracle Stella ignoré**, **5 tests Python
réussis**. Build natif isolé réussi : `native-7ec3f5b-923a6e28c4b4` (stage
contenant `skysoft_chat_compaction`). Parcours graphique réel
`tools/test_terminal_survival.py --settings` :
en environnement isolé — captures
`settings-chat-count.png` (une seule ligne pour trois doublons, suffixe gris
`(3)`, styles or/aqua, clic, survol, insertion et segment `tail` conservés ;
collisions or/rouge séparées en deux lignes `(2)`), `settings-reopened.png`,
`settings-hud-moved.png`. Assertions d'historique : fenêtre 5 vs 6 messages
(`five probe (2)`, `six probe` + `six probe (2)`), blocs de dividers
(`Settings divider probe (2)` sans les dividers `========`/`--------`) et
divider de longueur 5 traité comme message normal (`===== (3)`). Le parcours
pet `--pet` passe aussi sur ce même build :
en environnement isolé.

Limites : la comparaison pixel à pixel avec le client Java pour le chat n'a pas
été faite ; les autres réglages Chat listés dans le tableau ne sont pas portés
par cette passe.

### Horodatage et copie du chat — validation native

- `src/chat_timestamp.rs` reprend les quatre formats du JAR ; le profil utilise
  `[HH:mm] ` en DARK_GRAY. Toutes les lignes visibles sont décorées, y compris
  les premières occurrences et les dividers, sans polluer la clé de compactage.
- La régression des dividers venait de leur identité enregistrée avant la
  reconstruction du texte horodaté. Elle est maintenant enregistrée après
  décoration ; les dividers attachés sont de nouveau retirés avec leur message.
- `src/chat_copy.rs` et `src/mixins/chat_copy_snapshot.rs` reprennent le hit test
  SkySoft (marges de fond, échelle, ligne et défilement). La lecture est faite
  au moment de l'entrée, pas depuis une ancienne frame. Le presse-papiers est
  écrit uniquement dans le callback natif autorisé, après un clic explicite.
- Le réglage personnel `copyChat.settings.key=1` signifie **clic droit GLFW**,
  pas clic gauche. La copie contient le parent complet, sans codes couleur ni
  préfixe horaire ajouté, avec le compteur compacté. Un préfixe ressemblant à
  une heure dans le texte utilisateur n'est pas supprimé arbitrairement.
- Les bindings clavier de Copy Chat sont maintenant câblés avec les codes
  GLFW de la configuration (pas les scancodes plateforme). La confirmation
  est ajoutée au tick suivant, pas pendant le callback immuable.
- Preuve : build `native-7ec3f5b-ab3e8e32bd04`,
  en environnement isolé, parcours `--settings` entièrement
  vert ; capture `settings-chat-copy.png` inspectée (message multilignes,
  horodatage gris foncé, compteur, confirmation). Vérification du presse-papiers
  réel avec `wl-paste`, clic gauche ignoré et clic hors chat sans réutilisation
  d'un ancien message. Le compactage, ses événements/styles, la fenêtre cinq/six
  messages et les divider blocks restent validés.
  Nouvelle passe isolée également réussie,
  avec conservation explicite de `[12:34] literal user clock stays` à la copie.
- Tests Rust : **172 réussis, 1 ignoré**. Le prototype HUD et le pet restent
  **désactivés** ; aucune activation globale et aucune comparaison pixel à
  pixel Java/Horizon ne sont revendiquées.

### Suite chat : clavier, historique et animations

- `chat_history_capacity` reprend la limite SkySoft activée, réparée entre
  100 et 1 000, sans diminuer la capacité demandée par un autre module.
  Le prébuild natif épinglé a conservé 100 dans le premier parcours à 300 :
  une extension avant insertion dans le mixin couvre aussi ce cas.
  Le réglage personnel reste **100**, `isHistoryRetained=false` : aucun fichier
  d'historique SkySoft lu/importé et aucune persistance de chat ajoutée.
- La copie clavier recalcule le parent sous le curseur à chaque pression.
  Le parcours isolé utilise Left Shift (GLFW 340), sans rebinder le profil réel.
  Clics non configurés et pressions hors chat ne réutilisent pas l'ancienne ligne.
- `src/chat_motion.rs` reprend `ChatMotionProfile` : déplacement vertical de
  `0.72 × lineHeight`, réponse 7.25 ; ouverture de `clamp(0.018 × height,5,9)`,
  réponse 6.0. Les durées personnelles restent **150 / 170 ms**.
  L'arrivée est arrêtée pendant le défilement ; pas d'animation d'ouverture
  pendant le sommeil. Le masquage d'indicateur activé est repris.
  L'animation horizontale Horizon n'est pas superposée à celle de SkySoft ;
  aucun réglage Horizon personnel n'est réécrit.
- `tools/SkysoftChatMotionOracle.java` appelle directement la classe du JAR
  installé avec Kotlin stdlib. Valeurs à 25 / 50 / 75 % vérifiées dans les tests
  Rust ; résultats bruts conservés hors dépôt.
- Build **`native-7ec3f5b-61e054e7fd8a`**, preuves :
  - premier essai isolé :
    `--settings --copy-keyboard --history-limit 300 --chat-motion`, entièrement
    vert, captures début/repos d'ouverture et d'arrivée inspectées. Les durées
    sont augmentées à 300 / 700 ms **dans ce fixture seulement** pour capturer
    les mouvements ; assertions sur les déplacements des fonds à l'écran.
  - deuxième essai isolé :
    `--settings --history-limit 1000`, entièrement vert avec clic droit personnel
    et durées personnelles. Vérification des 1 000 dernières lignes après
    débordement (plus ancienne conservée = probe 0007).
- Tests : **175 Rust réussis, 1 ignoré**, **5 Python réussis**, `py_compile` et
  `git diff --check` OK.
- Les onglets étaient encore absents de cette passe ; ils sont traités ci-dessous.

### Onglets chat : affichage, filtre et saisie

- `src/chat_tabs.rs` adapte `ChatTabs`, `ChatTabMessageRouter`,
  `ChatTabFeedbackTracker`, `ChatTabCommandResponseTracker`,
  `PixelButtonRenderer` et sa palette. Canaux personnels **All / DM / Party**,
  position **ABOVE** inchangés ; `GUILD` est également reconnu.
- Filtrage à `Chat::add_lines` : les messages cachés gardent leur composant,
  leur signature et leur place dans l'historique, avec zéro ligne affichée.
  Changer d'onglet réutilise le `rewrap` natif, sans annulation/réinjection.
  Compactage, horodatage et copie restent liés au vrai parent.
- Le routage reprend les expressions système du JAR, exclut `From stash:`,
  conserve les messages clients `[Skysoft] ` dans tous les canaux et suit les
  réponses aux listes friends/party/guild par identité, canal cible et origine.
  Timeout **3 s**, au plus **100 lignes** de contenu ; séquence exacte des
  séparateurs d'erreur party après un essai d'envoi.
- Seule la saisie manuellement soumise depuis le chat change de destination :
  `pc`, `r` ou `gc`. Une sélection d'onglet n'émet **aucun paquet**.
  Les commandes explicites gardent leur contenu et leur chemin d'origine.
  Les hooks de donjon restent passifs.
- Géométrie, bord chanfreiné, biseau, accent et couleurs viennent du JAR.
  Les contrôles sont enregistrés avec les widgets natifs et testés par le
  chemin `click-button`, pas seulement par coordonnées.
  Tab / Shift+Tab et Entrée / Espace sélectionnent puis rendent la saisie ;
  les suggestions et la complétion d'une saisie non vide ne sont pas capturées.
- Correction d'une régression détectée graphiquement : un événement Espace
  synthétique sans callback de caractère ne doit pas supprimer le premier
  espace de la phrase suivante.
- `tools/SkysoftChatTabsOracle.java` appelle le JAR installé pour les trois
  positions et les prédicats système ; résultats
  dans le relevé local de l’oracle.
- Build **`native-7ec3f5b-37790665ec4b`**, trois parcours `--settings --chat-tabs`
  entièrement verts, captures inspectées :
  - ABOVE : premier essai isolé ;
  - UNDER : deuxième essai isolé ;
  - RIGHT + copie clavier + historique 300 + animations :
    dernier essai isolé.
  Les tests capturent les quatre envois manuels attendus (`pc`, `/f list`, `r`,
  chat All), vérifient l'absence d'envoi à la sélection et lisent le
  presse-papiers de la ligne réellement affichée après filtrage.
- **181 tests Rust réussis, 1 ignoré ; 5 Python réussis**, `py_compile`,
  formatage et `git diff --check` OK.
- Limites : son de navigation aléatoire SkySoft non porté, contrôle manette
  physique non testé, pas de comparaison pixel à pixel au client Java ni de
  validation Hypixel réelle. Cette passe ne termine pas le reste du port HUD,
  interface/inventaire/monde/loot ; le prototype global et le pet restent off.

### Écarts connus : ne pas les masquer

- Le HUD pet a maintenant un chemin de rendu ; sa parité complète n'est pas
  encore établie. Ses réglages sont importés **sans substitution**.
  Sources déjà localisées :
  `ActivePetOverlay{,Kt}`, `ActivePetTracker`, `PetTabWidgetReader{,Kt}`,
  `PetWidgetStateTracker`, `PetStoragePetItems`, `PetDisplayRenderer{,Kt}`,
  `PetDisplayTextFormatter`, `PetXpAnimationState`.
  Le pet actif utilise icône 1.5, fond circulaire noir alpha 58/59,
  padding arrondi 4, aucun border ring, objet tenu bottom-right,
  textes **PET_NAME / NEXT_LEVEL / HELD_ITEM** à gauche et centrés.
  Exp-share visuel et textes désactivés. Le widget `Pet:` du Tab est une
  source d'état ; ce n'est pas une permission de choisir un pet arbitraire.
  Les courbes, exact/arrondi, skins résolues, Autopet et retrait sont traités ;
  comparer encore les animations et compléter le cache par profil/réconciliation.
- Actionbar d'origine pas encore séparée des ressources : risque de double
  affichage en activant ce prototype. Préserver les segments inconnus et leur
  formatage, les soins accolés et les données secrets/skills.
- Skill EXP HUD pas encore porté.
- Transition interpolée mana normal/overflow, suppression du bobbing,
  cas Rift, changements de résolution HudPosition et animations d'objet :
  fidélité non encore établie.
- Vitesse : corriger la normalisation sprint (Skysoft divise `getSpeed` par
  1.3 en sprint), ne pas annoncer une valeur identique sur ce prototype.
- Nom tenu : conservation complète du style/italique et alpha à comparer.
- En cas de monture/locator, ne pas masquer toute la contextual info bar
  pour supprimer seulement l'XP : le hook actuel doit encore être affiné.
- Fonds sans outline, variantes de réglages autres que le profil importé,
  attaque/offhand de la hotbar et changement d'échelle : tests complémentaires.

## Autres fonctionnalités actives à porter ou à auditer

| Groupe | Réglages actifs observés | État |
|---|---|---|
| Informations | Party/lootshare, Spotify, horloge 24 h, FPS/Ping/TPS vertical | Non portés ici ; Spotify exige intégration/authentification séparée |
| Interface | Better Tab, scoreboard déplacé, recipe book masqué, effets vanilla masqués, cooldown shortbow masqué, bobbing désactivé, boutons menus masqués | Non portés ici |
| Monde | Zoom (sans touche bindée), ciel/horizon/vide noirs | Non portés ici |
| Loot | Farming profit NPC Sell, item change log, titres drops ≥2M | Non portés ici |
| Inventaire | Equipment dans inventaire, boutons personnels, smooth swapping, alerte inventaire plein, taille têtes, tooltip scroll | Non portés ici |
| Stockage | Storage previews, messages sacks masqués | Non portés ici |
| Combat | Healing Pool, Bestiary Helper, Slayer highlight/target line + alertes spawn/cocoon | Comparer au port existant ; pas de parité démontrée |
| Chat | Smooth chat, historique long, compactage, onglets, timestamps, copie | Chemins personnels testés nativement, dont onglets et réponses sociales ; limites son/manette/comparaison Java ci-dessus. Persistance non ajoutée (désactivée dans le profil) |
| Farming | Highlight pests, No Crop Rotation | Non portés ici |
| Pets | HUD détaillé, highlight active pet | Non portés ici |
| Divers | Death sounds ; Hide Glitch Mobs, Hide Bugged Nameplates, Player Head Skin Fix | Non portés ici |
| Déjà partiellement portés | Item List, protection objets, slot bindings | Voir `docs/PORT_MAP.md` ; ne pas assimiler leur port existant à une parité complète Skysoft |

Les limites antérieures de l'Item List (mobs, graphiques, enchères, regroupements
de tiers, etc.) restent applicables. Aucun réglage d'un autre mod n'a été
désactivé pour faire croire à une migration Skysoft complète.

## Validation historique de la première passe HUD

- `cargo test` : **137 tests réussis** ; import Python : **2 tests réussis** ;
  `tools/test_geometry.sh`, `cargo fmt` et `git diff --check` : OK.
- Tests Rust ajoutés : parsing ressources ciblé par glyphes, overflow,
  ancrages/échelle avec valeurs personnelles, coins glossy et formatage
  conditionnel des nombres.
- Tests Python : import exact des sous-arbres, exclusion des descendants
  désactivés, absence d'écriture dans la configuration source, prototype off.
- **Pas de capture comparative Java/Horizon ni validation Hypixel.**
- `native-build` officiel lancé avec des dossiers utilisateur isolés.
  Lors de cet essai, le launcher refusait avant compilation :
  **« The mod tools for the Dec 13 update aren't ready yet »**.
  Aucun succès de compilation native ne doit être déduit de `cargo test`.
- Aucune installation, sélection de version, modification de `options.txt`,
  ouverture/fermeture du jeu ni écriture dans les instances personnelles.

Le blocage du build indiqué ci-dessus est **historique** : les mixins HUD,
pet et compactage chat compilent maintenant nativement dans un launcher isolé
([STELLA_UI_PARITY.md](STELLA_UI_PARITY.md), dernier build
`native-7ec3f5b-923a6e28c4b4`). Prochaine étape : comparer pet et chat au client
Java et compléter les écarts du bloc HUD **avant activation** ; le prototype
reste désactivé (`enabled=false`, `petEnabled=false`).
