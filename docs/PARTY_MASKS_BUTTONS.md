# Masks, inventory buttons and party features — work in progress

## Validation boundary

The initial pass deferred compilation and client launch. For later Rust and
native build results, see the [tracker](OPTIMIZATION_TRACKER.md). These results
do not establish visual parity or behavior on Hypixel.

A static review of the inventory-button editor was completed: F8 opening,
editor rendering, click/drag/release/scroll/key/char routing, hit-testing in
GUI coordinates, pending-key capture, deferred save on commit/release/close and
merge-preserving writes were checked against the SDK signatures. No blocking
type or routing error was found by that review. It is not a substitute for a
Rust build or an in-game test.

## Implemented source

- Odin 0.3.6 InvincibilityTimer: Spirit/Bonzo/Phoenix icons, equipped-mask
  stripe, local proc alert, ready/active/cooldown colors, two decimal places,
  server-Ping-based countdown and world reset. Bonzo reads the last exact
  cooldown lore line or falls back to 180 seconds.
- SkySoft inventory canvas: nine requested commands in 32 imported positions,
  six public icon models, F8 creation/duplication/deletion/dragging, editable
  command/icon/scale and style/anchor controls. Clicking with a carried stack
  consumes the click but does not execute the command; editor previews never
  execute commands. Typed changes are saved on commit/release rather than
  writing a file on every character.
- Odin Better Party Finder: bounded public requests off the game thread,
  five-minute memory cache, stats components and manual kick link.
  Auto-kick is not implemented and stays disabled.
- Noamm Auto Requeue: completion-header observation, default `/joininstance`,
  one-second delay, leader check, minimum five players, downtime veto and
  duplicate-completion protection. Party Helper and Auto Requeue have separate
  F8 switches. No party dissolution/recreation is performed.
- Selected Noamm Party Helper actions: `!reinv`/`!reinvite` requests followed
  by reinvitation after the player leaves, former-member DM requests, and
  `!dt`/`!undt` tracking.

The party tracker queries `/p list` once per observed SkyBlock world when
these features require a roster. Incomplete/expired lists do not authorize
automatic actions. Queue commands are cancelled when the world changes or
leader/minimum-size checks fail before dispatch.

## Known gaps

- SkySoft editor: full icon-search grid, complete keyboard/mouse binding
  capture and layout-sharing menu remain incomplete. Native layout/rendering
  has not been compared pixel-for-pixel.
- Party Finder: formatting, hover colors, secrets source and all inventory/MP
  calculations still require direct reference comparison and fixture tests.
  Unknown data is displayed as `?`, not fabricated.
- Party Helper: other enabled commands (`!w`, floor commands, transfer,
  ping, etc.), party-list reformatting, complete downtime UI and the original
  feedback timing/rendering are not yet a full port.
- Auto Requeue's safety cancellation and roster refresh are native adaptations,
  not established Java parity.

## Deferred checks

1. Rust compile and unit tests, including the bounded public-NBT parser.
2. Noamm chat replays: complete/partial roster, party transfer, reinvite,
   downtime, repeated completion header and world switch during delay.
3. Inventory editor input, save/reload and occupied-cursor interaction.
4. Native graphical comparisons for mask placement/scaling, the nine icons,
   F8 controls and Party Finder hovers.

Attribution: `licenses/odin/`, `licenses/skysoft/`, `licenses/noamm/`.
