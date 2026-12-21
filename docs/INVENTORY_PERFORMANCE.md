# Inventaire : diagnostic CPU et cache des détails de crash

## Capture locale analysée

La capture utilisateur du 20 décembre 2026 dure environ 37 secondes, dont
environ 32 avec l'inventaire ouvert. Elle montre :

- inventaire ouvert : environ 78–85 FPS, 11–12 ms CPU par image,
  environ 0,85–1,1 ms GPU ;
- après fermeture : environ 175–179 FPS, environ 5,2 ms CPU par image ;
- `item_crash_details` : 3 122 des 9 021 échantillons CPU du thread principal,
  soit environ 34,6 % de la capture complète (temps inclusif, non additionnable
  aux fonctions parentes).

Le code Horizon construit les détails de crash avant chaque dessin d'objet.
`format!("{extra:?}")` parcourt et formate les composants complets, y compris
les données serveur préservées par `Wire`. Cette conversion est répétée même
si l'objet n'a pas changé. `T: inf (immediate)` confirme que ce symptôme n'est
pas un plafond du limiteur FPS. La capture brute reste locale, hors dépôt.

## Correctif dans les sources

Le mixin `cached_item_crash_details` intercepte uniquement
`horizon_client::game::item_draw::item_crash_details`.

- Les trois clés et leurs valeurs restent présentes : Item Type, Item
  Components, Item Foil. Aucun changement de modèle, de texture ou de gameplay.
- Seul le texte Debug des composants est mémorisé par identité d'`Arc<StackData>`.
  Le type et le glint sont relus à chaque appel.
- Le cache conserve l'Arc : son adresse ne peut pas être réutilisée pour un
  autre objet tant que l'entrée existe. `ItemStack::data_mut` utilise
  `Arc::make_mut` ; une modification reçoit donc une nouvelle identité et
  un nouveau diagnostic.
- Cache LRU par thread : au plus 128 entrées et 8 Mio de texte retenu.
  Les composants conservés par ces entrées s'ajoutent à ce budget de texte.
  Un diagnostic trop volumineux est toujours complet, mais n'est pas conservé.

## Audit de la passe inventaire

Les quatre tests isolés de `src/item_crash_cache.rs` passent avec `rustc --test`
(aucun SDK ni client compilé) : réutilisation, modification copy-on-write,
éviction LRU et budget de texte. `rustfmt --check`, la syntaxe TOML,
l'unicité des mixins et `git diff --check` passent.

Cette mesure historique précède les builds avec le cache Debug. Elle ne
mesure pas le gain de la passe actuelle.

| Chemin | Coût et changement |
|---|---|
| Modèles, sans Economy | Detexturify relisait tout le NBT, le convertissait en JSON, le sérialisait puis le reparsait pour lire trois champs, avant de recopier le patch. Le mixin conserve maintenant les composants visuels par identité d’`Arc`, avec les deux variantes de cooldown si nécessaire. Le moteur résout toujours le modèle avec le contexte et l’animation courants. |
| Protection et rangement | Les décorations ne renormalisent les UUID que si le stack du slot a changé. La géométrie native est relue lorsque nécessaire : un livre de recettes peut masquer le panneau sans changer sa taille. Le stockage n’est plus observé sur les inventaires ordinaires, ne réencode pas une page identique et ignore les cartes largement hors du clip. |
| Tooltips | Largeur et identité du tooltip mémorisées à contenu égal, et tampon de commandes réutilisé. La recoloration lit ses tags directement ; le chroma animé continue d’être recalculé. |
| Economy | Les lignes de prix du stack survolé sont régénérées si son contenu, les options, la révision du marché ou sa péremption change. Chest Profit compare les stacks à chaque relevé (200 ms), et garde le classement/texte préparé tant que les entrées ne changent pas. |
| Item List | Le panneau et les cases visibles sont préparés sur changement de dimensions, page, recherche, favoris ou catalogue. Les prix de l’info et du tooltip sont mis à jour avec la révision et la péremption du marché. Les modèles déjà visibles et le contenu du HUD continuent d’être dessinés. |
| Autres écrans et passes | F8 ne dessine que dans son propre écran. Terminaux et Leap conservent leurs chemins dédiés. Le flou et le HUD de fond restent visibles : les supprimer rendrait la comparaison graphique invalide. Les timings du moteur couvrent leurs coûts en plus des passes SkyCore. |

## Profilage

Lancer avec `SKYCORE_INVENTORY_PROFILE=1` pour obtenir dans la sortie du client
une ligne toutes les 240 images d’inventaire. Les valeurs sont
**moyenne / maximum en µs par image** : préparation, premier plan, fin de
rendu, slots, stockage, Economy, prix au survol, Item List, tooltip et HUD.
Certaines passes sont imbriquées ; ne pas additionner leurs valeurs. Le
profilage est désactivé si la variable est absente.

```bash
SKYCORE_INVENTORY_PROFILE=1 ~/.local/bin/horizon-play-skyblock
```

Le microbenchmark reproductible des prix au survol ne dessine aucun pixel :

```bash
cargo test --release --locked measure_hover_price_cpu -- --ignored --nocapture
```

## Résultats mesurés

Build de référence : `native-7ec3f5b-09d775d9229e`. Les chiffres ci-dessous
proviennent de trois sources distinctes et ne doivent pas être additionnés.

**Banc headless (llvmpipe).** Comparaison `native-7ec3f5b-708fb47db5ae` →
`native-7ec3f5b-153604753c29`, modes `off`, `market` et `list`, inventaire
ouvert : temps CPU moyen par image 39,2 ms → 31,3 ms, passe `render` du HUD
36,8 ms → 28,8 ms, GPU 35,8 ms → 27,7 ms. Le compositeur logiciel et le HUD
dominent ces totaux ; ils ne mesurent ni la RTX ni Hypixel et ne prouvent
aucun gain de FPS en jeu.

**Profil SkyCore (même banc, mode `list`).** Moyenne / maximum en µs par image :
`pre` 2,0/6,6 ; `foreground` 99,9/157,5 ; `post` 230,0/1201,0 ; `slots`
97,4/152,4 ; `storage` 0 ; `economy` 0 ; `price_tooltip` 0 ; `item_list` 0 ;
`tooltip` 0,2/0,5 ; `hud` 361,1/1188,5. Le banc n'ouvre pas le viewer Item
List, d'où `item_list = 0` : le cache de conversion des stacks au dessin n'est
pas couvert par cette ligne.

**Microbenchmark release, sans rendu.** Prix du stack survolé :
0,971 µs/image (ancien formatage) → 0,026 µs/image (lignes réutilisées), soit
environ 37× moins de CPU sur ce seul chemin.

**Validation.** `cargo fmt --check`, `cargo test` (268 réussis, 2 ignorés) et
`tools/test_geometry.sh` passent sur le checkout de travail. Un export propre
de l'index (`git checkout-index`) compile et passe 152 tests, 1 ignoré : il ne
contient pas les ports non suivis du checkout, donc il ne certifie pas leur
comportement. Windows reste non validé.

**Limites.** Aucun FPS Hypixel/RTX n'a été mesuré. Le cache de conversion
`item_stack` est borné à 512 entrées, indexé sur l'identité de valeur du stack
(item, composants partagés, compteur, dégâts, origine, stacks imbriqués) ; il
suppose que le registre d'objets ne change pas en cours de session. Les passes
imbriquées du profil ne s'additionnent pas.
