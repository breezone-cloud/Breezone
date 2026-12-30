# Maison 3D

*[English version](3d-home.md)*

La page **Maison 3D** montre votre maison et l'état de vos appareils, pièce par pièce. Le plan se fait
dans un navigateur, avec un compte administrateur ; l'application mobile l'affiche ensuite.

La page est masquée au départ : activez-la dans **Réglages › Maison › Menu**.

## Sommaire

- [Trois façons de faire le plan](#trois-façons-de-faire-le-plan)
- [L'essentiel pour un modèle 3D](#lessentiel-pour-un-modèle-3d)
- [Préparer le modèle](#préparer-le-modèle)
- [Exporter le fichier](#exporter-le-fichier)
- [Importer et vérifier](#importer-et-vérifier)
- [Problèmes fréquents](#problèmes-fréquents)

## Trois façons de faire le plan

- **Le dessiner** dans Breezone, à main levée ou par-dessus une image ou un PDF de votre plan.
- **Le demander à Claude ou ChatGPT**, à partir d'une photo de chaque étage.
- **Importer un modèle 3D** fait avec SketchUp, Blender, Sweet Home 3D ou un autre logiciel. La suite de
  cette page explique comment le préparer.

## L'essentiel pour un modèle 3D

Breezone se sert surtout de deux choses : **le nom des groupes** et **la forme des murs**.

1. Un groupe par étage et par type d'objet, au premier niveau du fichier, avec un nom clair.
2. Tous les étages à leur vraie hauteur, dans le même fichier, avec le sol du rez-de-chaussée à 0.
3. Des murs qui se touchent, avec une épaisseur, et un morceau de mur au-dessus de chaque porte.
4. Les toitures, les plafonds, les meubles et l'extérieur dans des groupes à part.
5. Un sol ou un plafond par pièce, qui porte le nom de la pièce.
6. Un export en **KMZ** (SketchUp) ou en **GLB** (les autres logiciels).

Rien de tout cela n'est obligatoire : un fichier sans groupes est découpé d'après les hauteurs. Mais
plus le fichier est rangé, moins il reste à corriger.

## Préparer le modèle

### Les groupes

Voici un fichier bien rangé :

```text
RDC murs
RDC sols
RDC ouvertures
RDC plafonds
RDC mobilier
Etage 1 murs
Etage 1 sols
Etage 1 ouvertures
Etage 1 plafonds
Etage 1 mobilier
Toitures
Terrain
Jardin
```

Le nom de chaque groupe dit ce qu'il contient. Les majuscules et les accents ne comptent pas, et les noms
anglais et espagnols sont compris aussi.

| Contenu | Mots reconnus dans le nom |
| --- | --- |
| Étage | `RDC`, `Rez-de-chaussée`, `Étage 1`, `Niveau 1`, `Sous-sol`, `Cave`, `Combles`, `Grenier`, `Mezzanine` |
| Toiture | `Toit`, `Toiture` |
| Plafonds | `Plafond` |
| Meubles | `Mobilier`, `Meubles`, `Déco` |
| Extérieur | `Terrain`, `Extérieur`, `Jardin`, `Clôture`, `Haie`, `Végétation`, `Arbres`, `Piscine`, `Carport`, `Voisin`, `Mitoyen` |
| À ignorer | `Personnage`, `Silhouette` |

- **Les groupes d'un même étage doivent dire le même étage** : « RDC murs » et « RDC volets » forment un
  seul étage.
- **Quand un nom contient plusieurs de ces mots**, l'extérieur passe d'abord, puis les plafonds, les
  meubles, les toitures et enfin les étages. « RDC mobilier » est donc bien un groupe de meubles, mais
  « RDC murs côté jardin » part à l'extérieur : évitez ce genre de nom.
- **Nommez tous les groupes** : dès qu'un étage est reconnu, un groupe au nom inconnu est pris pour des
  meubles.
- **Pas plus de 40 groupes au premier niveau**. Au-delà, les noms ne sont plus lus et le fichier est
  découpé par hauteur.

### Les étages

- Mettez tous les étages dans le même fichier, l'un au-dessus de l'autre, à leur vraie hauteur. Le
  rez-de-chaussée est l'étage dont le sol est le plus près de la hauteur 0.
- Chaque étage a besoin d'un sol plat.
- Vous pouvez aussi importer un seul étage par fichier.

### Les murs

- **Fermez les pièces** : les murs doivent se toucher aux angles. Un trou réunit deux pièces.
- **Faites passer le mur au-dessus des portes**. Les pièces sont cherchées à 2,25 m du sol : une ouverture
  qui monte jusqu'au plafond réunit les deux pièces.
- **Donnez une épaisseur aux murs**, comme dans la réalité. Dans un étage vu seul, les cloisons sont coupées
  et leur épaisseur se voit. Les murs extérieurs du fond restent entiers ; ceux qui sont devant les pièces ne se
  voient plus que par transparence, et les meubles hauts s'abaissent avec eux.
- **Fermez le tour de la maison** : un mur extérieur est reconnu à ce qu'il sépare une pièce du dehors. Sinon,
  il est coupé comme une cloison.
- **Ne mettez pas les toitures ni les plafonds avec les murs** : ils cacheraient l'intérieur.

### Les noms des pièces

Dans le groupe des sols ou des plafonds, faites un objet par pièce et donnez-lui son nom : « Salon »,
« Chambre parents », « Plafond cuisine ». La pièce prend ce nom dans Breezone.

- Un sol qui sert de nom doit être plat (moins de 10 cm d'épaisseur) et à la hauteur du sol de l'étage.
- Un sol commun à plusieurs pièces ne peut en nommer qu'une correctement.
- Une pièce sans nom s'appelle « Pièce 2 », « Pièce 3 »… : vous la renommez ensuite.

### Les fenêtres

- Mettez les vitres dans un matériau **transparent** : c'est ce qui les fait reconnaître. Dans un
  fichier sans vitre, ce sont les trous des murs extérieurs qui comptent.
- Les fenêtres et les portes vont avec leur étage, par exemple dans « RDC ouvertures ».

### Les meubles

Faites un groupe par meuble, avec son nom, dans le groupe « Mobilier » de l'étage. Chacun peut alors
être déplacé, tourné, copié ou supprimé dans Breezone, et associé à un appareil. Les morceaux qui se
touchent, sans groupe, sont réunis en un seul meuble. Au-delà de 300 meubles par étage, les plus petits
restent fixes.

### L'extérieur

Le terrain, le jardin, les clôtures et la maison voisine se voient autour de la maison entière et sur la
vue « Terrain », pas quand un seul étage est affiché. Le terrain prend la taille de ce que le fichier
contient. Seuls les objets qui ont un nom et font moins de 5 m peuvent être déplacés.

### L'échelle

Dessinez à la vraie taille. Les mètres, centimètres, millimètres, pouces et pieds sont devinés, et la
largeur se corrige à l'import. Des murs de biais par rapport aux axes sont redressés.

## Exporter le fichier

| Logiciel | Format conseillé |
| --- | --- |
| SketchUp | **KMZ** (Fichier › Exporter › Modèle 3D) |
| Blender et la plupart des autres | **GLB** |
| Sweet Home 3D | **OBJ**, dans un ZIP avec son fichier MTL et ses textures |

Les formats DAE, FBX, 3DS, USDZ, 3MF et STL sont lus aussi. STL n'a ni noms, ni couleurs : gardez-le pour
le cas où vous n'avez rien d'autre. Un fichier `.skp` ne peut pas être lu directement.

- **Textures** : elles doivent être dans le fichier. Le KMZ et le GLB les contiennent ; pour les autres
  formats, mettez tout dans un ZIP.
- **Taille** : 300 Mo au plus pour le fichier, et 60 Mo par étage une fois converti. Réduisez les grandes
  textures et les plantes très détaillées si besoin.
- Avant d'exporter, supprimez ce qui ne sert pas : personnages, cotes, objets cachés.

Le fichier est lu dans votre navigateur. Seuls les étages convertis sont envoyés, à votre serveur Breezone
et nulle part ailleurs.

## Importer et vérifier

1. Ouvrez **Maison 3D**, puis déposez le fichier. Si la maison existe déjà : **Modifier › Importer**.
2. Regardez les **étages trouvés**. S'ils sont faux, essayez « Par hauteur » à la place de « Par
   groupes ».
3. Affichez **chaque étage** : vous devez voir l'intérieur, sans toiture ni plafond.
4. Vérifiez les **groupes du fichier** : la liste à droite de chaque nom change son type.
5. Contrôlez la **largeur**, la **profondeur** et l'**orientation**.
6. Parcourez les **pièces trouvées**, puis choisissez **Importer** et **Enregistrer**.

Ensuite, dans **Modifier**, vous pouvez renommer les pièces, déplacer ou effacer des murs, détecter les
fenêtres et placer vos appareils.

Réimporter un fichier remplace les étages choisis :

- Les modules placés sur le plan et les meubles ajoutés à la main restent en place.
- Un module associé à un meuble du fichier le suit, si ce meuble garde son nom et sa taille. Donnez donc un nom aux
  objets que vous associez.
- Les murs modifiés et les ouvertures ajoutées dans Breezone sont à refaire.
- La liste **Modules à replacer** montre, avant l'import, ceux dont le meuble a disparu ou qui sont hors de la
  maison. Si tout est décalé, corrigez **Vers la droite** et **Vers l'avant**.

Pour l'application mobile, ouvrez une fois la page
Maison 3D dans un navigateur avec un compte administrateur : elle prépare l'aperçu.

## Problèmes fréquents

| Ce que vous voyez | Ce qu'il faut faire |
| --- | --- |
| Une toiture ou un plafond cache un étage | Donner au groupe le type « Toit » ou « Plafonds ». S'il est mélangé aux murs, le séparer dans le logiciel. |
| Une maison voisine ou un jardin dans un étage | Donner au groupe le type « Extérieur ». |
| Il manque des murs ou des cloisons | Vérifier que leur groupe a le type « Étage », et non « Meubles ». |
| Trop d'étages, ou pas assez | Associer les groupes au bon étage dans la liste, ou essayer « Par hauteur ». |
| Deux pièces n'en font qu'une | Fermer les murs et ajouter le morceau de mur au-dessus de la porte, ou séparer la pièce dans **Modifier › Pièces**. |
| Une pièce sans nom ou mal nommée | La renommer dans Breezone, ou nommer son sol ou son plafond dans le fichier. |
| La maison est couchée sur le côté | Bouton **Redresser un modèle couché**. |
| La maison est trop grande ou trop petite | Corriger la largeur : le reste suit. |
| Des surfaces blanches ou sans texture | Exporter avec les textures, en KMZ, en GLB ou dans un ZIP. |
| « Fichier trop lourd » | Réduire les textures, retirer les objets très détaillés, ou importer un étage par fichier. |
