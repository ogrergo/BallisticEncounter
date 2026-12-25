# Planètes

**Statut du design :** ✅ Dans le jeu

**Parallaxe :** Oui

## Aujourd'hui dans le jeu
Chaque archer sur sa planète, plus 1 à 3 petites planètes ; chaque planète attire les flèches, qui se mettent facilement en orbite.

- **Rien ne gêne les orbites** (Louis, 2026-12-24) : ni arbre, ni cactus, ni autre obstacle.
- **Orbites** (`crates/core/src/planets.rs`) : une flèche qui longe une planète à moins de 9 m, à une vitesse entre 0,7 et 1,4 fois celle d'une orbite ronde, est guidée vers une orbite à 3,2 m du sol ou plus, au-dessus des têtes. Après 20 s de vol, elle redescend. Sur 21 000 tirs, 26 % font au moins un tour (2 % avant).
- **Atmosphère** (Louis, 2026-12-24) : 2,5 m autour de chaque planète, de plus en plus dense vers le sol. Elle seule freine les flèches : dans l'espace, aucun frottement. Le halo dessiné s'arrête au même endroit.
- **Moutons** (`animals.rs`) : trois par manche. Touchés, ils arrêtent la flèche. Une flèche en orbite passe au-dessus d'eux.
- Décor : `crates/client/src/planets.rs`.

## Identité en une phrase
💡 Des mondes de poche dans la nuit, chacun avec son climat. (proposition Claude)

Maquette animée et jouable : https://claude.ai/artifact/359uvtotjkms5JCtjDrUBS#planetes

## Palette et ambiance
- ✅ Nuit indigo vers mauve, étoiles crème. Planètes vertes, sable, glace et lune. Trait `#222744`, flèches claires. (proposition Claude)

## Fond en parallaxe
- ✅ Fond étoilé en couches (proposition Claude).
- ✅ Trois rangs d’étoiles, une voie lactée à plat, une comète, et deux constellations : un arc et un lapin. (proposition Claude, maquette du 2026-12-24)

## Décor du terrain [cosmétique]
- ✅ Un climat par planète : prairie (herbe, mares), désert (dunes), glace, lune à cratères, tirés au sort avec la graine. Une petite planète de glace a un anneau : c'est un décor, pâle et sans contour, que les flèches traversent. (proposition Claude, maquette du 2026-12-24)
- ✅ La flèche laisse une traînée d’étoiles, qui aide à lire les orbites. (proposition Claude, maquette du 2026-12-24)
- ✅ La planète touchée s’enfonce un peu puis revient. (proposition Claude, maquette du 2026-12-24)

## Nouvelles mécaniques [jeu]
- ✅ Orbites faciles et atmosphères, voir plus haut.
- 💡 À garder pour plus tard : la flèche glisse sur la planète de glace, comme à la Montagne. (proposition Claude, maquette du 2026-12-24)

## Animaux
- ✅ Moutons qui font le tour de leur planète en broutant. (proposition Claude, maquette du 2026-12-24)

## Matrice des interactions

| Flèche \ élément | | | |
| --- | --- | --- | --- |
| Normale | | | |
| Explosive (feu + souffle) | | | |
| Téléportation | | | |
| Rebondissante | | | |
| Shotgun | | | |

## Questions ouvertes
- 

## Idées en vrac
- 

## Captures et références
- 
