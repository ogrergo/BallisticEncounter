# Identité visuelle des cartes

Un fichier d'idées par carte, pour designer chaque carte avant de
l'implémenter. Ce sont des fichiers de travail : seuls le décor et les animaux de
Collines, le fond de Montagne et le style commun (archers, flèches,
obstacles), sont codés.

| Carte | Fichier | Parallaxe | Statut du design |
| --- | --- | --- | --- |
| Collines | [collines.md](collines.md) | Oui | 🔨 En cours |
| Montagne | [montagne.md](montagne.md) | Oui | 🔨 En cours |
| Grotte | [grotte.md](grotte.md) | Oui | ✅ Dans le jeu |
| Cube | [cube.md](cube.md) | Non (probablement) | 💡 En réflexion |
| Boucle | [boucle.md](boucle.md) | Non (probablement) | 💡 En réflexion |
| Îles flottantes | [iles-flottantes.md](iles-flottantes.md) | Oui (proposé) | 💡 En réflexion |
| Planètes | [planetes.md](planetes.md) | Oui (proposé) | 💡 En réflexion |

« Aléatoire » n'a pas de fichier : elle reprend le décor de la carte tirée.

Statuts du design d'une carte : 💡 En réflexion → ✏️ Design validé →
🔨 En cours → ✅ Implémenté.

## Comment on travaille

- Louis écrit ses idées dans le fichier de la carte, en vrac si besoin,
  dans la section qui correspond (ou dans « Idées en vrac »).
- Claude range, complète et pose les questions dans « Questions ouvertes ».
- Chaque idée porte un statut : 💡 Idée, 👍 Retenu, ❌ Écarté (avec la raison
  en une ligne, pour ne pas y revenir).
- Chaque idée porte aussi un type :
  - **[cosmétique]** : ne change pas la partie (herbes qui brûlent, brouillard,
    animaux qui s'enfuient). Côté client seulement.
  - **[jeu]** : change la trajectoire ou les dégâts (glace qui fait glisser la
    flèche). Doit vivre dans `crates/core`, être déterministe au bit près
    (multijoueur) et passer par l'IA (elle doit savoir en tenir compte).
- Quand le design d'une carte est validé (✏️), on en fait une PR
  d'implémentation dédiée, et l'idée passe dans `docs/features.md`.
- Les obstacles et les terrains qui rebondissent sont des caractéristiques de
  chaque carte, pas des options du salon (Louis, 2026-12-24).
- Une idée qui sert à plusieurs cartes va dans « Briques communes » ci-dessous,
  et chaque carte y renvoie au lieu de la recopier.

## Style commun : Carnet rond

👍 Choisi par Louis le 2026-12-24 pour tout le jeu et toutes les cartes.

- Des formes rondes, avec un seul trait de contour et une seule ombre nette par
  forme. Peu de détails.
- Les archers sont les mêmes sur toutes les cartes : tête ronde, tunique,
  capuche, membres épais, écharpe au vent. Ils sont dessinés comme le décor.
- D'une carte à l'autre, seuls changent les couleurs, le décor et la lumière.
- Modèle à suivre : la maquette de Collines,
  https://claude.ai/artifact/CxrrWakSsj2pocyGHdHELQ
- Dans le code : `crates/client/src/style.rs` (contour, ombre, archer). Le
  décor de Collines est dans `crates/client/src/hills.rs`, les nuages et la
  brume dans `crates/client/src/sky.rs`.
- Les six autres cartes, en maquette jouable à valider : https://claude.ai/artifact/359uvtotjkms5JCtjDrUBS
- Les six styles comparés : https://claude.ai/artifact/93fkJuh3wF4yCnydzVzxvD

## Briques communes

Ce qu'on devra construire une fois pour toutes les cartes.

### Fond en parallaxe
- Plusieurs couches derrière le terrain (ciel, loin, moyen, proche), chacune
  qui se décale moins que la caméra : plus elle est loin, moins elle bouge.
- Utile surtout pendant le zoom de visée → vue globale du vol, et quand le
  salon fait glisser la carte.
- Les couches sont générées depuis la graine de la carte (même décor pour tous
  les joueurs, et un autre à chaque manche), ou dessinées à la main : à décider.
- Rappel rendu : pas de couleurs semi-transparentes sur le canevas (on voit le
  blanc de la page à travers). Mélanger les couleurs à la main.

### Arbres [jeu]
La même logique sur toutes les cartes (demande de Louis, 2026-12-24) :
- Un arbre avec un contour est opaque et solide : les flèches se plantent dans
  le tronc et dans le feuillage.
- Il brûle ; il reste ensuite un tronc noir et des branches nues, et les
  flèches passent là où était le feuillage.
- Un arbre du fond est pâle, sans contour, et on ne peut pas le toucher.
- Seules la forme et les couleurs changent d'une carte à l'autre (arbre rond,
  sapin, cerisier). Le cactus et les
  gros champignons sont solides aussi, mais ils ne brûlent pas.
- Dans le code : `crates/core/src/trees.rs` (squelette, collision) et
  `crates/client/src/trees.rs` (dessin). Une nouvelle espèce s'ajoute dans
  `TreeKind`.

### Décor du terrain qui réagit aux flèches [cosmétique]
- Petits éléments posés sur le sol (touffes d'herbe, cailloux, neige, etc.)
  qui réagissent sans changer la partie : se plient au passage d'une flèche,
  s'envolent avec un souffle, brûlent avec une flèche en feu.
- Comme la simulation est la même chez tous les joueurs, ces réactions peuvent
  être calculées côté client à partir des flèches simulées : tout le monde voit
  la même chose sans message réseau.

### Ambiance
- Brouillard léger, nuages, poussière, neige qui tombe… Indique la hauteur ou
  la distance sans gêner la lecture des trajectoires.

### Petits animaux [jeu]
- Oiseaux, lapins, chauves-souris… qui ont peur des flèches (s'enfuient quand
  une flèche passe ou se plante près d'eux) et sont poussés par les souffles.
- 👍 Un animal touché meurt : la flèche se plante dedans et ils tombent
  ensemble (Louis, 2026-12-24).
- Conséquence : l'animal arrête la flèche, donc il change la partie. Sa
  position doit être calculée dans `crates/core`, à l'identique chez tous les
  joueurs, et l'IA doit en tenir compte.

### Matrice des interactions
Ce que chaque flèche fait au décor. 👍 = choix de Louis, 💡 = proposition de
Claude. Une carte ne remplit sa propre matrice que pour ce qui lui est propre.

| Flèche | Herbe et fleurs | Arbres | Lapins et oiseaux | Nuages et brume | Passe dans le feu |
| --- | --- | --- | --- | --- | --- |
| Normale | 👍 Se plante et vibre un peu ; les brins autour se couchent puis se relèvent. | 💡 Se plante dans le tronc : l’arbre frémit et perd quelques feuilles. | 👍 Se plante dedans, l’animal meurt et tombe avec la flèche. | 💡 Ouvre un sillage qui se referme doucement. | 💡 S’enflamme et allume l’herbe là où elle tombe. |
| Explosive | 👍 Met le feu, qui se propage de touffe en touffe. | 👍 L’arbre brûle ; il reste un tronc carbonisé, presque immobile. | 💡 Le feu les grille, le souffle fait voler les autres en tournoyant. | 💡 Perce un trou rond dans le nuage. | 💡 Son souffle éteint les flammes proches et envoie des braises plus loin. |
| Téléportation | 💡 L’herbe s’aplatit en cercle au départ et à l’arrivée de l’archer. | 💡 Des feuilles partent avec l’archer et retombent là où il arrive. | 💡 Un lapin près du point d’arrivée se retrouve à l’ancienne place de l’archer. | 💡 L’archer arrive avec un petit nuage autour de lui. | 💡 L’archer arrive avec le foulard qui fume. |
| Rebondissante | 💡 À chaque rebond, une vague part dans l’herbe, comme sur un trampoline. | 💡 Le tronc plie comme un ressort et la renvoie ; pluie de feuilles. | 💡 Assomme l’animal, rebondit dessus et peut en toucher un autre. | 💡 Les boules du nuage tremblent comme de la gelée. | 💡 Sème une étincelle à chaque rebond : plusieurs petits feux. |
| Shotgun | 💡 Fauche une bande d’herbe, les brins volent. | 💡 Casse de petites branches et fait tomber beaucoup de feuilles. | 💡 Tous les oiseaux s’envolent d’un coup ; peut en toucher plusieurs. | 💡 Cinq sillages en éventail. | 💡 Cinq flèches enflammées, donc cinq départs de feu. |
| Trou noir | 💡 L’herbe se couche vers lui, les fleurs s’arrachent et tournent autour. | 💡 Les branches se tendent vers lui, les feuilles partent en spirale. | 💡 Les lapins glissent vers lui, les oiseaux battent des ailes à contresens, puis sont avalés. | 💡 Étire les nuages en spirale. | 💡 Aspire les flammes : c’est la flèche qui éteint le feu. |

La flèche qui prend feu en traversant des flammes est [jeu], codée sur
Collines : elle enlève toujours 1 PV, mais un arbre brûlé laisse passer les
flèches (voir [collines.md](collines.md)).

## Idées en vrac (toutes cartes)
- 
