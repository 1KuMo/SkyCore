# Feuille de route — validation en jeu

Le découpage est terminé. Consulter le [tracker](OPTIMIZATION_TRACKER.md)
pour le build à lancer et la [carte des ports](PORT_MAP.md) pour le statut
des fonctionnalités. Ces vérifications portent sur le build sélectionné,
indépendamment des essais réussis sur des snapshots plus anciens.

1. Démarrer `skyblock` avec le tag natif attendu et ouvrir F8. Vérifier la
   recherche par libellé et chemin, puis revenir au jeu sans changer de profil.
2. Entrer dans les Catacombes depuis le Dungeon Hub. Vérifier la carte,
   les portes, les waypoints, les contours et le score lors de changements
   du tab et du sidebar. Observer qu’une observation ancienne ne réactive
   pas une clé consommée.
3. Vérifier l’apparition et le retrait des indices Tic-Tac-Toe, le tracé
   des trois paliers Ice Fill et la succession des leviers Water Board.
   Une observation insuffisante ne doit pas produire d’indice. Relever les
   timings Water Board séparément de la géométrie.
4. Vérifier Leap avec une cible disponible, morte ou déconnectée. Dans
   l’inventaire, ouvrir une fiche Item List, désactiver son option, puis
   contrôler sa fermeture, l’indépendance du profit de coffre et le
   rafraîchissement des prix.
5. Si un problème apparaît, noter le tag, le réglage, la scène et l’action
   précise. Pour des baisses de FPS, comparer des temps d’image sur des scènes
   comparables. La validation native et graphique sous Windows reste distincte.

### Nouveaux HUD et zoom des terminaux

- **M4 — Thorn Mob Counter :** activer l’option F8, vérifier que le compteur
  apparaît après l’entrée chez Thorn, suit l’anneau jusqu’à 30 et repart avec
  la vague suivante. En F4 il doit rester masqué, sauf si `Include F4` est
  activé (25 cases). Il doit disparaître à la fin ou en quittant le donjon.
- **F6/M6 — Terracotta Timer :** activer l’option F8. Comparer le temps
  restant à la barre d’intérêt de Sadan, notamment après un kill. Sans barre,
  le HUD indique le temps écoulé si le début a été entendu. Vérifier la
  disparition à `ENOUGH!`, puis l’absence de reprise en entrant en Giants.
- **F7/M7 — terminaux :** activer `Custom Terminal Interface`, puis
  `Maximize Custom Terminals`. Comparer plusieurs facteurs, dont le maximum
  avec une petite fenêtre. Cliquer manuellement au centre et au bord de
  cases, dans les espaces vides et pendant Melody ; vérifier que le slot
  affiché est bien celui ciblé et que le mode normal est inchangé.

Pour préparer une publication après validation, suivre la
[checklist GitHub](GITHUB_CHECKLIST.md).
