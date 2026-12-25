# Montagne

**Statut du design :** 🔨 En cours (« oui, tu peux commencer », Louis, 2026-12-25)

**Parallaxe :** Oui

## Aujourd'hui dans le jeu
Une haute montagne entre chaque paire d'archers voisins : il faut tirer en cloche. Preset : vent.

Décor codé dans `crates/client/src/mountain.rs`, cosmétique : ciel du matin,
deux chaînes de montagnes en parallaxe, téléphérique, refuge au loin, neige
épaisse au sommet, brouillard que les flèches ouvrent, flocons, neige soulevée
par les flèches, petite avalanche après une explosion.

Pas encore codé : sapins, marmottes, plaques de glace.

## Identité en une phrase
💡 Un col enneigé au petit matin : on tire en cloche par-dessus le sommet. (proposition Claude)

Maquette animée et jouable : https://claude.ai/artifact/359uvtotjkms5JCtjDrUBS#montagne

## Palette et ambiance
- 💡 Ciel bleu givré vers rose pâle, neige blanche à ombre bleutée, roche gris lavande, sapins vert sourd. Trait `#47526d`. (proposition Claude)

## Fond en parallaxe
- 💡 Chaînes de montagnes lointaines en plusieurs couches (idée Louis : parallaxe sur les montagnes).
- 💡 Deux chaînes de montagnes pâles aux sommets enneigés, et un téléphérique qui traverse au loin et se balance avec le vent. (proposition Claude, maquette du 2026-12-24)

## Décor du terrain [cosmétique]
- 💡 Nuages ou brouillard léger en haut de la montagne, qui indique la hauteur (idée Louis).
- 💡 Neige sur les sommets (proposition Claude).
- 💡 Neige épaisse au sommet, plus fine en bas, et flocons poussés par le vent. (proposition Claude, maquette du 2026-12-24)
- 💡 Brouillard en boules autour du sommet, qui indique la hauteur ; les flèches l’ouvrent, et il se referme. (proposition Claude, maquette du 2026-12-24)
- 💡 Sapins qui ploient au vent, solides comme tous les arbres (voir README) ; une flèche qui s'y plante fait tomber leur neige. (proposition Claude, maquette du 2026-12-24)
- 💡 Une explosive dans la pente lance une petite avalanche. (proposition Claude, maquette du 2026-12-24)
- 💡 Refuge avec une fenêtre allumée et une cheminée qui fume. (proposition Claude, maquette du 2026-12-24)

## Nouvelles mécaniques [jeu]
- 💡 Glace sur la montagne : la flèche glisse au lieu de rebondir ou de se planter, une sorte de déviation (idée Louis). À préciser : où est la glace (sommet seulement ?), comment la flèche glisse (garde sa vitesse le long de la pente, puis repart ou s'arrête ?), et une flèche qui glisse jusqu'à un archer le blesse-t-elle ?
- 💡 Plaques de glace, une sur chaque versant : la flèche normale glisse le long de la pente au lieu de se planter, puis repart au bout de la plaque. L’explosive explose, la rebondissante rebondit. Une flèche qui a glissé blesse comme une autre. (proposition Claude, maquette du 2026-12-24)

## Animaux
- 💡 Petits animaux (idée Louis, toutes cartes) : lesquels ici ? Chamois, rapaces, marmottes ?
- 💡 Marmottes : elles se dressent, et plongent dans la neige quand une flèche tombe près d’elles. (proposition Claude, maquette du 2026-12-24)

## Matrice des interactions

| Flèche \ élément | | | |
| --- | --- | --- | --- |
| Normale | | | |
| Explosive (feu + souffle) | | | |
| Téléportation | | | |
| Rebondissante | | | |
| Shotgun | | | |

## Questions ouvertes
- Le brouillard cache-t-il un peu les flèches qui le traversent, ou reste-t-il purement indicatif ?
- La glace est-elle là à chaque manche, ou tirée au sort ?

## Idées en vrac
- 

## Captures et références
- 
