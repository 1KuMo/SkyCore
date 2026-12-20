# Dungeon player outlines

Player outlines are cleared outside the Catacombs, including inherited team
outlines. Inside a dungeon, `entity_glow.player_class_glow` enables outlines
only for other live, online players whose exact name and class were observed
in the dungeon party tab. Unknown players and player-shaped NPCs not in that
roster receive no outline. No class is inferred from words in an entity name.
The local player remains unoutlined.

The outline palette is independent of the existing Skyblocker map/Leap palette:

| Played role | Outline RGB |
| --- | --- |
| Mage | Blue `#0000FF` |
| Tank | Green `#00FF00` |
| Berserker | Orange `#FF8800` |
| Archer | Red `#FF0000` |
| Healer | Purple `#8800FF` |

NPC-tagged names (`[NPC]`, after removing formatting) and villager, wandering
trader, armor-stand and display/interaction entities are explicitly unoutlined.
The player roster gate also excludes unrecognized player-shaped NPCs without
that label. This does not claim a universal NPC classifier for arbitrary
server-defined mobs: identification uses the available entity type, label and
party observations. Existing hostile dungeon-mob, secret-bat and Slayer
highlight logic is otherwise retained.

Three dependency-free tests cover the palette, player gating and NPC type/label
exclusions. A separate integrated party-observer test covers missing, offline
and dead teammates; it has not been run against the SDK. No native build or
in-game rendering validation was performed for this change.
