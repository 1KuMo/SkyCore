# Noamm party adaptations

`src/party_helper.rs` adapts the installed NoammAddons 1.3.7-legit
`AutoRequeue`, selected `PartyHelper` actions, `PartyUtils` observations,
and `DungeonListener`'s run-completion header.

The installed JAR's `fabric.mod.json` declares CC0-1.0.
Upstream: https://github.com/Noamm9/NoammAddons
License: https://creativecommons.org/publicdomain/zero/1.0/legalcode

Native modifications include bounded parsing, completion deduplication,
fresh-roster checks, cancellation on world/party changes, and local feedback.
Only explicitly requested queue commands, roster queries and reinvitations
are automated. There is no automatic combat, movement, disbanding or kicking.
No JARs, decompiled sources, credentials or profile-storage files are bundled.

This is a partial port, not a parity claim: the other Party Helper commands,
party-list reformatting and its full downtime UI are not implemented here.
Compilation and graphical validation are deferred at the user's request.
