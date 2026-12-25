# Collines

**Statut du design :** 🔨 En cours

**Parallaxe :** Oui

## Aujourd'hui dans le jeu
Collines douces tirées au sort à chaque manche. Preset : vent, obstacles (rocher, muret, arbre), roche. C'est la carte par défaut.

Déjà en Carnet rond : ciel, soleil, nuages, deux rangs de collines et moulin en parallaxe, herbe et fleurs au vent, ombre des nuages, rochers, muret avec lierre, arbres, lumière différente selon la manche (plein jour, fin d'après-midi, petite pluie, matin brumeux), écharpe au vent, flèches qui vibrent en se plantant.

Les animaux sont dans la partie : trois lapins et deux oiseaux par manche (voir plus bas).

Les lapins effrayés se cachent dans leurs terriers, et les oiseaux se posent sur les arbres et le toit de la maison. Des papillons vont de fleur en fleur et des abeilles tournent autour d'une ruche [cosmétique].

La mare, le muret qui casse, les torches, le feu et la petite maison sont aussi dans la partie (voir « Obstacles »).

Les sons sont dans le jeu (voir « Sons »).

## Identité en une phrase
👍 Un monde paisible et vivant, où tout bouge un peu avec le vent (Louis, 2026-12-24).

Maquette animée : https://claude.ai/artifact/CxrrWakSsj2pocyGHdHELQ (refaite en Carnet rond).

## Palette et ambiance
- 👍 Palette douce (Louis).
- 👍 Traits simples, formes rondes, dessin procédural, archer simple (Louis).
- 👍 Tout bouge un petit peu : herbe, arbres, décor (Louis).
- 👍 Nuages en boules (Louis). En Carnet rond : une seule forme à contour, avec une ombre nette. 👍 Gros nuages blancs et brume dans le jeu comme dans la maquette (Louis).
  Dans le jeu (`crates/client/src/sky.rs`) : des nuages bas, visibles même pendant la visée, et d'autres plus hauts. La brume est forte le matin brumeux, moyenne sous la pluie et en fin d'après-midi, à peine visible en plein jour (choix Claude, à valider).
- 👍 La vue ne bouge pas pendant le vol, même quand une flèche monte très haut : on voit toutes les flèches en même temps (Louis). Un repère en haut de l'écran montre une flèche sortie de la vue (proposition Claude).
- 👍 L'écharpe de l'archer flotte dans le vent (Louis).
- 👍 Flèches redessinées comme dans la maquette, qui vibrent un peu en se plantant (Louis).
- 💡 Teintes de la maquette : ciel `#bfdadb` vers crème `#faeed6`, sol `#b2c088`, feuillages `#a3bd80` / `#b9c98a` / `#94b48c`, trait `#4a4f45` (proposition Claude).
- 👍 Une flèche qui traverse un nuage écarte ses boules, et ouvre un sillage dans la brume ; tout se referme ensuite (Louis).

## Univers graphique
👍 Carnet rond, le style commun à toutes les cartes (Louis, 2026-12-24) : voir [README.md](README.md#style-commun--carnet-rond). La maquette de Collines sert de modèle.

## Fond en parallaxe
- 💡 Collines lointaines plus pâles derrière le terrain, sur 2 ou 3 couches (idée Louis : parallaxe sur les collines). La maquette en montre 3, avec de petits arbres et une couche de nuages.

## Décor du terrain [cosmétique]
- 👍 Touffes d'herbe qui bougent avec le vent (Louis).
- 👍 Elles brûlent quand une flèche en feu tombe à côté, et le feu se propage d'une touffe à l'autre (Louis).
- 👍 Arbres dessinés avec un squelette de branches au lieu de rectangles ; les branches et le feuillage bruissent avec le vent (Louis).
  Dans le jeu (`crates/core/src/trees.rs`, dessin dans `crates/client/src/trees.rs`) : large feuillage étalé comme dans la maquette, 6 à 8 m de large. Une flèche le fait frémir et tomber quelques feuilles, et le vent en détache aussi.
- 👍 Les arbres brûlent aussi. Il reste un tronc tout carbonisé, bien plus statique (Louis).
- 💡 Les touffes se plient au passage d'une flèche ou d'un souffle (proposition Claude).
- 💡 Des trous entre les groupes de touffes arrêtent le feu, pour qu'il ne brûle pas toute la carte ; le vent pousse le feu dans son sens (proposition Claude).

## Nouvelles mécaniques [jeu]
- 

## Animaux
- 👍 Des petits lapins, faits d'ensembles de ronds dessinés de manière procédurale (Louis).
- 👍 Des oiseaux (Louis).
- 👍 Touchés, ils meurent : la flèche se plante dedans et ils tombent ensemble par terre (Louis).
- 👍 Toucher un animal annule la flèche, aussi en plein vol (Louis).
- Dans le jeu (`crates/core/src/animals.rs`, dessin dans `crates/client/src/animals.rs`) : la flèche reste dans l'animal et ne gêne plus les tirs suivants. Une téléportation est annulée, un trou noir se referme, une explosive explose quand même et son feu tue les animaux proches. Les lapins fuient ce qui tombe à moins de 8 m. Un animal mort reste par terre jusqu'à la fin de la manche. L'IA voit les animaux quand elle cherche son tir (choix Claude, à valider).
- Les oiseaux volent en rond entre les archers, 8 à 15 m au-dessus du sol. Ils se posent aussi en haut d'un arbre ou sur le faîte du toit (un sur trois environ au début d'une manche), et repartent au bout d'un ou deux tours. Ils s'envolent tout de suite si une flèche les frôle (1,8 m), si quelque chose tombe à moins de 8 m ou si leur arbre prend feu, et ne se posent plus sur ce qui a brûlé (choix Claude, à valider).
- 💡 Ils ont peur des flèches ou sont poussés par les souffles (idée Louis, toutes cartes). Dans la maquette : les lapins fuient les flèches et le feu, les oiseaux s'envolent de leur branche et vont se poser sur un arbre qui n'a pas brûlé.

## Matrice des interactions
Voir le tableau commun dans [README.md](README.md#matrice-des-interactions).

## Questions ouvertes
- Combien de temps l'herbe reste brûlée : toute la manche (choix de la maquette, repris dans le jeu), ou elle repousse ?

## Obstacles [jeu]
- Arbres : règle commune à toutes les cartes, voir [README.md](README.md#arbres-jeu). Les grosses branches de côté, entre le tronc et le feuillage, laissent passer les flèches (choix Claude, à valider).

Les obstacles sont une caractéristique de la carte, plus une option du salon (Louis, 2026-12-24).
- 👍 Rochers ronds (Louis), avec de la mousse. Les flèches ricochent dessus, comme aujourd'hui.
- 👍 Vieux muret de pierre avec du lierre, qui se casse quand une flèche assez forte tape dessus (Louis). Dans la maquette : au-dessus de 15,5 m/s, ou avec le souffle d'une explosion ; les pierres sans appui tombent aussi. Une flèche plus lente ricoche.
  Dans le jeu (`crates/core/src/world.rs`, pour les murets de toutes les cartes) : à partir de 22 m/s (40 % de la puissance au départ de l'arc), la rangée touchée et tout ce qui est au-dessus tombent ; les deux rangées du bas restent. La flèche passe de l'autre côté en tournoyant, avec 30 % de sa vitesse. Une explosion à moins de 2,5 m casse aussi le muret. Il reste cassé toute la manche (choix Claude, à valider). Il fait 1,5 à 2,3 m de large et 2,2 à 3,6 m de haut.
- 👍 Petite maison qui brûle quand une flèche en feu la touche (Louis). Dans la maquette : le chaume brûle bande par bande, il reste les murs noircis et la charpente.
  Dans le jeu (`crates/core/src/house.rs`, dessin dans `crates/client/src/house.rs`) : une manche sur deux environ, à la place d'un des deux obstacles, sur un sol presque plat, à 8 m au moins des archers. Les flèches s'y plantent. Une flèche en feu, une explosion ou l'herbe en feu à côté brûle le toit en 3,5 s : les flèches passent alors entre les poutres, et les murs arrêtent toujours (choix Claude, à valider).
- 👍 Torches qui allument les flèches qui passent à travers la flamme (Louis). 💡 Toute flamme fait pareil : herbe, arbre ou toit en feu (proposition Claude). 👍 Une flèche enflammée enlève 1 PV, comme une flèche normale : le feu ne brûle que le décor (Louis).
  Dans le jeu (`crates/core/src/fire.rs`, dessin dans `crates/client/src/fire.rs`) : deux manches sur trois, une torche à 5 à 8,5 m devant chaque archer. Une flèche allumée met le feu à l'herbe là où elle touche ; une explosion aussi. Le feu avance de touffe en touffe à 3,5 m/s environ, plus vite dans le sens du vent, et s'arrête aux trous. Il passe de l'herbe aux arbres et inversement. L'herbe brûlée le reste toute la manche. Un arbre brûlé perd son feuillage : les flèches passent à travers, celles qui y étaient plantées tombent, et seul le tronc les arrête encore. Le tour attend la fin d'un feuillage qui brûle, pas celle de l'herbe. Les arbres brûlent sur toutes les cartes ; l'herbe et les torches n'existent que sur Collines (choix Claude, à valider).
- 👍 Petite mare qui fait plouf et annule la flèche rebondissante (Louis). 💡 Elle éteint aussi les flèches en feu, explosive comprise (proposition Claude).
  Dans le jeu (`crates/core/src/pond.rs`) : une mare de 6 à 9 m entre les archers, deux manches sur trois environ, jamais à moins de 5 m d'eux. La flèche coule au fond : plus de rebond, et l'explosive n'explose pas. Une téléportation dans l'eau dépose l'archer sur la rive (choix Claude, à valider).

## Détails d'ambiance [cosmétique]
- 👍 Moulin au loin, dont les ailes suivent le vent (Louis).
- 👍 Papillons et abeilles (Louis). Dans le jeu (`crates/client/src/insects.rs`) : trois papillons, et trois abeilles avec une ruche accrochée au premier arbre. Ils ne sortent pas sous la pluie, et la ruche disparaît si l'arbre brûle (choix Claude, à valider).
- 👍 Terriers où les lapins se cachent (Louis). Un lapin caché ne peut pas être touché, donc c'est aussi [jeu].
  Dans le jeu (`crates/core/src/animals.rs`) : jusqu'à deux terriers par manche, chacun près d'un lapin. Un lapin effrayé court vers un terrier libre à moins de 8 m, y reste un tour ou deux, et rien ne l'y touche, même une explosion. Un seul lapin par terrier. Entre deux tours, il pointe parfois les oreilles. La butte n'arrête pas les flèches (choix Claude, à valider).
- 👍 Ombre des nuages qui glisse sur les collines (Louis).
- 👍 Lumière qui change à chaque manche (Louis). Maquette : plein jour, fin d'après-midi, petite pluie, matin brumeux.

## Sons
Grille des sons : https://claude.ai/artifact/JUDz7MjNggFgGsRwCc78Yf. Louis ne veut pas de cacophonie.

- 👍 Gardés (Louis, 2026-12-24) : bruissement des feuilles, chants d'oiseaux, arc qui se tend, départ de la flèche, flèche qui siffle, flèche dans le sol, dans le bois, choc sur la pierre, muret qui s'écroule, plouf, archer touché, explosion, rebond, téléportation, tir en gerbe, trou noir, envol d'oiseaux, oiseau touché, lapin touché, flèche qui s'allume, crépitement, début de manche, victoire.
- ❌ Enlevés (Louis) : vent (gardé d'abord, puis « assez insupportable » en jeu), petite pluie, grincement du moulin, abeilles, grillons, bonds de lapin, toit qui s'effondre, feu qui s'éteint, fin du temps de visée, musique de fond.

Dans le jeu (`crates/client/src/sound.rs` décide quoi jouer, `web/sound.js` fabrique les sons) : les sons de tir, d'impact et de flèches spéciales jouent sur toutes les cartes ; les feuilles et les oiseaux seulement sur Collines. Un nombre limité de voix par son, six sons à la fois au plus sauf les forts, et un archer touché baisse le reste un instant (choix Claude, à valider).

## Captures et références
- 
