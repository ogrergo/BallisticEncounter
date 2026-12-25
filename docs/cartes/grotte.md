# Grotte

**Statut du design :** ✅ Dans le jeu

**Parallaxe :** Oui (proposé)

## Aujourd'hui dans le jeu
Louis a validé ce design le 2026-12-24. Preset : obstacles (ici, deux gros champignons).

- Stalactites (`crates/core/src/cave.rs`) : touchée, ou à moins de 4 m d'une
  explosion, une stalactite tremble 0,7 s, tombe et se brise. Elle enlève 1 PV
  à l'archer dessous, et ne repousse pas pendant la manche. Il y en a toujours
  une au-dessus de chaque archer au départ.
- Gros champignons : ils renvoient toutes les flèches, sauf l'explosive, qui
  éclate dessus. Ils ne brûlent pas (décision de Louis, 2026-12-24). Ils remplacent arbres, rochers et murets.
- Trois chauves-souris (`animals.rs`) : elles dorment à la voûte, s'envolent
  quand une flèche passe à moins de 4 m, puis se raccrochent. Touchées, elles
  arrêtent la flèche.
- Décor : `crates/client/src/cave.rs`.

## Identité en une phrase
💡 Une grotte endormie, qui s’allume au passage des flèches. (proposition Claude)

Maquette animée et jouable : https://claude.ai/artifact/359uvtotjkms5JCtjDrUBS#grotte

## Palette et ambiance
- ✅ Roche prune, fond bleu pétrole, cristaux turquoise, roses et jaunes, champignons orangés. Trait `#2b2740`. Les flèches et leur trace sont claires pour rester lisibles. (proposition Claude)

## Fond en parallaxe
- ✅ Deux rangs de colonnes, et au bout du tunnel une ouverture sur le jour d’où l’on voit Collines. (proposition Claude, maquette du 2026-12-24)

## Décor du terrain [cosmétique]
- ✅ Cristaux qui s’allument quand une flèche passe à moins de 6 m, puis s’éteignent lentement : on voit par où elle est passée. (proposition Claude, maquette du 2026-12-24)
- ✅ Lucioles. Pas de vent sous terre : l’écharpe pend. (proposition Claude, maquette du 2026-12-24)

## Nouvelles mécaniques [jeu]
- ✅ Une stalactite touchée tremble 0,7 s puis tombe, se brise, et blesse un archer dessous. (proposition Claude, maquette du 2026-12-24)
- ✅ Les gros champignons renvoient toutes les flèches, sauf l’explosive. (proposition Claude, maquette du 2026-12-24)

## Animaux
- 💡 Chauves-souris qui s'envolent quand une flèche passe (proposition Claude).
- ✅ Chauves-souris : elles dorment au plafond, s’envolent quand une flèche passe, puis se raccrochent. (proposition Claude, maquette du 2026-12-24)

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
