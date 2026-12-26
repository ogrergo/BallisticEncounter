# Cube

**Statut du design :** ✅ Dans le jeu

**Parallaxe :** Non

## Aujourd'hui dans le jeu
Un coffre à jouets fermé : parquet plat, deux murs et un plafond à 22 m, en coussins sur lesquels les flèches rebondissent. Entre les archers, des cubes empilés et de grosses boules qui bougent pour de vrai. Trois souris mécaniques courent sur le parquet et arrêtent la flèche qui les touche. Code : `client/src/toybox.rs` (décor et dessin des jouets), `core/src/toys.rs` (boules et cubes), `core/src/animals.rs` (souris).

## Identité en une phrase
✅ Un coffre à jouets fermé : les murs sont des coussins, tout rebondit. (proposition Claude, validée par Louis le 2026-12-24)

Maquette animée et jouable : https://claude.ai/artifact/359uvtotjkms5JCtjDrUBS#cube

## Palette et ambiance
- ✅ Papier peint crème rayé, parquet miel, coussins turquoise, moutarde et corail, coffre brun. Trait `#553a3a`. (proposition Claude)

## Fond en parallaxe
- ✅ Pas de parallaxe : papier peint fixe, avec les dessins des autres cartes accrochés au mur.

## Décor du terrain [cosmétique]
- ✅ Coussins qui s’écrasent sous le choc puis regonflent, avec une petite étoile à l’endroit du rebond.
- ✅ Deux mobiles au plafond, qui se balancent quand une flèche passe ou qu'une explosion les souffle.
- ✅ Toupies et boîtes du diable au fond, pâles et sans contour : les flèches passent devant. Plus de cube ni de ballon pâles, pour ne pas les confondre avec les vrais.
- 💡 Le diable qui sort de sa boîte. (proposition Claude)

## Nouvelles mécaniques [jeu]
- ✅ Gros jouets solides entre les archers, avec une vraie physique (demande de Louis, 2026-12-26 : sans obstacle, on se touchait tout de suite). Soit une pile de trois cubes au milieu et une boule de chaque côté, soit une grosse boule seule ; toujours symétrique.
- ✅ Les jouets gardent leur place d'un tour à l'autre. Un archer percuté à plus de 1,5 m/s perd un PV (une fois par jouet et par tour) et est projeté ; plus lent, le jouet s'arrête contre lui. Une souris est écrasée.
- ✅ L'IA contourne les jouets, mais ne cherche pas à écraser avec. (choix Claude)

## Animaux
- ✅ Trois souris mécaniques, avec leur clé dans le dos : elles vont et viennent, font demi-tour aux murs et devant les archers, et filent quand une flèche tombe tout près.

## Matrice des interactions

| Flèche \ élément | Boule | Cube |
| --- | --- | --- |
| Normale | Rebondit et la pousse | S'y plante, le pousse et le suit |
| Explosive (feu + souffle) | Éclate et la souffle | Éclate et renverse la pile |
| Téléportation | Rebondit | Arrive au pied du cube |
| Rebondissante | Rebondit et la pousse | Rebondit et le pousse |
| Shotgun | Cinq poussées | Cinq poussées |
| Trou noir | L'attire jusqu'à lui (12 m, 5 s au plus) | L'attire aussi, sauf celui où il est planté |

## Questions ouvertes
- Aucune.

## Idées en vrac
- 

## Captures et références
- 
