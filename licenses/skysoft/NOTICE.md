# Skysoft source adaptation

`src/head_display_size.rs` and the GUI player-head rendering hook reference
Skysoft 0.1.33 `features.inventory.HeadDisplaySize`,
`config.HeadDisplaySizeDetailsConfig` and `mixin.GuiGraphicsExtractorMixin`.
The original setting range and centered GUI scaling are implemented through
Horizon’s item renderer and SkyCore’s F8 settings. The adaptation retains
LGPL-3.0-only provenance.

`src/tooltip_pan.rs` additionally adapts Skysoft 0.1.33
`com.skysoft.gui.tooltip.TooltipPanSession` / `TooltipPanFrame`:
bounded motion, start-at-top for tall tooltips and smoothing. The native
integration uses the enabled preset's ten-pixel wheel speed, with native
clipping and a text-only tooltip scope; it does not port WASD/chat handling.
The adapted module is LGPL-3.0-only. See `docs/INVENTORY_VISUALS.md`.

`src/skysoft_hud.rs` is a modified, Rust adaptation of the following classes
from **Skysoft 0.1.33**, authored by the Skysoft contributors:

- `com.skysoft.features.inventory.InventoryHud{,Part,Renderable,Kt}`
- `com.skysoft.features.misc.custombars.{BarValue,CustomBarPart,CustomBarRenderable,CustomBarTextElement,CustomBarTextElementKt,CustomBarsActionBarParser,VanillaCustomBarDisplay}`
- `com.skysoft.config.core.{HudPosition,HudPositionKt}`
- `com.skysoft.utils.render.BarFillDirectionKt`
- `com.skysoft.features.misc.HeartBobbing`, `com.skysoft.mixin.HeartLayoutMixin`
  (stabilisation des vrais cœurs capturés dans `src/mixins/skysoft_hearts.rs`).

`src/skysoft_actionbar.rs` reprend la reconnaissance des ressources de
`CustomBarsActionBarParser` / `SkyBlockStatGlyph`, avec filtrage des doublons
serveur demandé par l'utilisateur et conservation des composants restants.

`src/skysoft_server_info.rs` adapte `ServerInfoDisplay`, `SignalBarsRenderable`,
`ServerTpsEstimator`, `ServerPingTracker` et `RealTimeDisplay`. Le ping mesure
l'aller-retour des paquets de diagnostic standard de Minecraft.

`src/chat_compaction.rs` et `src/mixins/chat_compaction.rs` adaptent
`com.skysoft.features.chat.ChatCompactor`, `com.skysoft.features.chat.PreparedChatMessage`
et les portions de compactage de `com.skysoft.mixin.ChatComponentMixin` :
clé canonique du composant rendu, compteur gris sans `x`, retrait de la ligne
précédente par identité et blocs de dividers (`trackDividerBlock`). La règle
d'expiration de 5 messages intermédiaires / 60 s est une contrainte du port
demandée pour Horizon ; les limites et validations sont dans
`docs/SKYSOFT_PARITY.md`.

`src/chat_timestamp.rs`, `src/chat_copy.rs`, `src/chat_motion.rs` et les
mixins chat associés adaptent `ChatTimestamps`, `ChatCopy`, `ChatMotionProfile`,
`ChatMotionSettings`, `AnimationClock` et les portions correspondantes de
`ChatScreenMixin` / `ChatComponentMixin`. La capacité d'historique reprend
`ChatFeatureSettings` / `ChatHistorySettingsConfig` ; la persistance désactivée
du profil personnel n'est ni lue ni importée.

`src/chat_tabs.rs` et les mixins d'onglets adaptent `ChatTabs`,
`ChatTabMessageRouter`, `ChatTabFeedbackTracker`, `ChatTabCommandResponseTracker`,
`ChatTabChannel`, `ChatTabPosition`, `PixelButtonRenderer`, `PixelButtonColors`
et les portions correspondantes de `ChatScreenMixin` / `ChatComponentMixin`.
La confirmation de copie reprend le préfixe et les dégradés de `SkysoftChat`.
Les oracles Java de développement appellent les classes du JAR installé ;
ils n'embarquent pas le JAR ni de source Minecraft.

`src/skysoft_pet.rs` est également une adaptation Rust modifiée :

- `com.skysoft.features.pets.PetTabWidgetReader{,Kt}`
- `com.skysoft.features.pets.PetMenuPatternsKt`
- `com.skysoft.features.pets.PetStoragePetItems.isExactPetExpText`
- `com.skysoft.features.pets.{ActivePetHighlighter,PetStoragePetItems,PetStorageService}`:
  active-pet background and border from the live menu's `petInfo.active` or
  `Click to despawn` lore, independent of the pet HUD.
- `com.skysoft.data.skyblock.pets.PetLevels`
- `com.skysoft.data.skyblock.pets.PetRepository.levelToXp`

`data/skyblock_core/skysoft_pet_constants.json` contient les constantes publiques
de `assets/skysoft/data/pet_constants.json` du même JAR, extraites sans modifier
les valeurs par `tools/import_skysoft_pet.py`. L'enveloppe conserve la provenance
et l'empreinte de la ressource. Elle ne contient pas de données de profil.
`src/skysoft_pet_render.rs` adapte également `PetDisplayRenderer{,Kt}`,
`PetDisplayTextFormatter`, `PetItemOverlayRenderable`, `CircularLayoutRenderable`
et la sélection des frames de `PetRepository`. Le calcul de couverture du
cercle provient de `circle_deferred.fsh` (LGPL-2.1-only, adapté de SkyHanni ;
licence LGPL-2.1 conservée ici). Le module Rust est LGPL-3.0-only.
`skysoft_pet_visuals.json` extrait les descriptions publiques des modèles de
`item_list/pets.json`, des skins/objets tenus de `item_list/items.json` et les
séquences de `pet_animations.json` ; aucune image Minecraft n'est copiée.
La portée et les limites sont décrites dans `docs/SKYSOFT_PARITY.md`.

Reference: the user's installed `Skysoft-0.1.33-mc26.2.jar`, inspected with
CFR 0.152. Project: <https://modrinth.com/mod/skysoft>.
The installed mod declares `LGPL-3.0-only` and `LGPL-2.1-only`; its bundled
licence texts accompany this notice. This adapted module is LGPL-3.0-only.
Changes, 19 December 2026: native Horizon read-only snapshots and rendering,
imported settings instead of Softconfig/Fabric, reduced scope explicitly
documented in `docs/SKYSOFT_PARITY.md`. Not the unmodified Skysoft mod.

`src/party_helper/display.rs` adapts `PartyDisplayHud.kt` from the same
local reference. It retains LGPL-3.0-only. The centered, transparent preset
and inventory-side actions were checked against that JAR and its settings.
Horizon supplies the native font and the face textures received from the
tab list. No Java bytecode or private settings files are redistributed.

No Mojang classes, assets, JARs, decompiled Minecraft sources, account tokens
or Skysoft profile-storage files are included.

`src/inventory_buttons.rs` adapts `InventoryButtonManager`, `InventoryButtonCanvas`,
`InventoryButtonLayout`, `InventoryButtonConfig`, button styles and creation/edit
actions. The native editor is not yet a full visual reproduction of
`InventoryButtonEditorScreen`: icon-search grid, complete key/mouse binding
capture and layout-sharing menu remain incomplete. The importer extracts only
explicitly requested button fields and public icon models, never profile storage.
