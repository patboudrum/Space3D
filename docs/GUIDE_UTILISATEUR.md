# Space3D — Guide de l'utilisateur

Space3D crée des images de science-fiction : on construit une scène (vaisseaux, stations, villes, planètes, étoiles, nébuleuses), on la regarde en temps réel, on la calcule par **path tracing** (lumière réaliste), puis on la retouche dans un **compositeur** (lueurs, grain, étalonnage…). Ce guide suit cet ordre. L'application existe en français et en anglais.

> **État du projet.** La version actuelle est `0.0.1`, une première version de travail. La dernière section liste ce qui n'est pas encore éprouvé ou pas encore fait.

## 1. Installer et lancer

### Windows 11
1. Lancez `Space3D-<version>-setup.exe`. L'installation est **par utilisateur** : pas de droits administrateur, dossier `%LOCALAPPDATA%\Programs\Space3D`.
2. Windows peut afficher un avertissement « SmartScreen » : l'installeur n'est pas signé (pas encore de signature de code). Choisissez « Informations complémentaires » puis « Exécuter quand même ».
3. Cochez ou non le raccourci Bureau ; le raccourci du menu Démarrer est toujours créé.
4. Désinstaller : « Applications installées » de Windows. **Vos projets et réglages ne sont jamais supprimés.**

### Linux
1. Téléchargez `Space3D-<version>-x86_64.AppImage`.
2. Rendez-le exécutable (clic droit → Propriétés → « Autoriser l'exécution », ou `chmod +x Space3D-*.AppImage`), puis double-clic ou `./Space3D-*.AppImage`.
3. Il utilise les bibliothèques de votre système (pilote graphique Vulkan, Wayland ou X11). Aucune installation n'est nécessaire ; supprimer le fichier suffit à le retirer. Sous une session **X11**, la bibliothèque `libxkbcommon-x11` doit être présente (paquet `libxkbcommon-x11-0` sous Debian / Ubuntu, `libxkbcommon-x11` sous Fedora) : sans elle l'application s'arrête au démarrage avec le message « Library libxkbcommon-x11.so could not be loaded ».

### Carte graphique
Space3D utilise la carte graphique (Vulkan sous Linux ; sous Windows, le pilote graphique de votre machine). Gardez le pilote à jour. Sur une machine sans carte graphique adaptée, l'application peut se rabattre sur un rendu logiciel, beaucoup plus lent. Le rendu final peut aussi être calculé par le processeur (section 6).

## 2. Premier lancement

Une fenêtre de **bienvenue** propose la langue et deux façons de commencer. Elle se rouvre à tout moment par le menu **Aide → Bienvenue…**, et **Aide → Visite guidée** présente les parties de la fenêtre une à une.

- **Facile** — un assistant en trois clics. Idéal pour obtenir une belle image tout de suite.
- **Avancé** — les quatre espaces de travail, tous les panneaux et tous les réglages.

Les boutons **Facile / Avancé** de la barre du haut permettent de basculer à tout moment : la scène est conservée.

Deux règles valent partout :
- **Tout est annulable** : `Ctrl+Z` annule, `Ctrl+Y` rétablit. L'infobulle des boutons Annuler / Rétablir dit quelle action sera défaite.
- **Les infobulles** : laissez la souris sur un bouton ou un réglage, une phrase explique à quoi il sert.

## 3. Mode Facile

1. **Choisissez un vaisseau** : Militaire, Cargo, Élégant ou Alien. L'assistant compose toute la scène autour : un monde, une étoile, de la lumière et un halo.
2. **Choisissez une ambiance** : Planète bleue, Géante gazeuse, Monde de glace ou Nébuleuse. Le vaisseau reste, le décor change.
3. **Rendre l'image** : calcule la scène par path tracing avec les réglages de rendu (taille et échantillons se règlent en mode Avancé). Le résultat apparaît dans l'onglet **Image**.

Les boutons utiles : **Nouvelle variation** (mêmes choix, autre vaisseau, autre ciel) et **Affiner en mode Avancé** (ouvre l'interface complète sur cette scène : chaque objet reste modifiable).

**Modèles de scène** : **Fichier → Nouveau depuis un modèle…** ouvre une galerie de scènes toutes faites (patrouille frontalière, cargo de géante gazeuse, mégapole au crépuscule, roue en orbite, épave à la dérive, méga-vaisseau sur le désert…). Vos propres objets restent en place ; Annuler retire le modèle. **Enregistrer comme modèle…** garde votre scène dans **Mes modèles** (clic droit pour supprimer).

## 4. L'interface

### Espaces de travail
Quatre onglets, qui réorganisent les panneaux selon la tâche (`Ctrl+1` à `Ctrl+4`) :

| Espace | Pour… |
|---|---|
| **Modélisation** | Vue 3D, Hiérarchie, Propriétés : construire et éditer les objets |
| **Scène** | mêmes panneaux, disposés pour composer la scène, plus la Bibliothèque (panneau encore vide dans cette version) |
| **Rendu** | Aperçu du rendu, Vue 3D, Réglages de rendu et Journal : régler et lancer le path tracing |
| **Composition** | Aperçu de la composition, Aperçu du rendu et Graphe de nœuds : retoucher l'image rendue |

Les panneaux se glissent pour les déplacer, se détachent dans une fenêtre (menu de l'onglet) et **Réinitialiser la disposition** remet l'espace de travail comme à l'origine. 

### La Vue 3D
- **Orbite** : clic milieu ou `Alt` + clic · **Déplacement** : `Maj` + clic milieu · **Zoom** : molette · **Vue par défaut** : `Début`.
- **Sélection** : clic sur un objet. En mode Face / Arête / Sommet, `Maj` + clic ajoute ou retire.
- **Outils** : `W` Déplacer, `E` Tourner, `R` Échelle — par le manipulateur (gizmo) affiché sur l'objet.
- **Modes de sélection** : `1` Objet, `2` Face, `3` Arête, `4` Sommet.
- **Opérateurs** : `Maj+E` Extruder, `I` Insérer, `B` Biseauter. Après la touche, glissez la souris : le résultat s'affiche en direct. Clic ou `Entrée` valide, `Échap` annule, `Ctrl` force un pas de 0,1, on peut aussi **taper la valeur** au clavier ; pour le biseau, la molette règle le nombre de segments.
- `N` / `Maj+N` : objet suivant / précédent. `Suppr` : supprimer la sélection.

### Hiérarchie et Propriétés
La **Hiérarchie** liste tout ce que contient la scène, en arbre : clic pour sélectionner, double-clic pour renommer, clic droit pour les actions (ajouter un enfant, supprimer, placer à la racine…). Les **Propriétés** montrent les réglages de l'objet sélectionné (position, matériau, générateur, modificateurs…).

### Palette de commandes et raccourcis
`Ctrl+K` ouvre la **palette** : tapez quelques lettres (les accents sont ignorés) pour trouver et lancer n'importe quelle commande. `F1` affiche tous les raccourcis. Ils se changent dans **Réglages → Raccourcis clavier** : un raccourci global doit contenir `Ctrl` ou `Alt` (ou être une touche F1–F12) ; `Échap`, `Entrée`, `Retour arrière` et `Tab` gardent leur rôle.

Raccourcis globaux par défaut : `Ctrl+N` nouveau · `Ctrl+O` ouvrir · `Ctrl+S` enregistrer · `Ctrl+Maj+S` enregistrer sous · `Ctrl+,` réglages · `F12` lancer le rendu · `F1` raccourcis.

## 5. Construire une scène

### Menu Ajouter
- **Formes** : groupe, plan, cube, cylindre, cône, sphère, tore.
- **Générateurs** (section 5.2), **Planètes**, **Étoiles**, **Lumières**, **Volumes**.

### 5.1 Éditer un maillage
- **Opérateurs** sur la sélection de faces / arêtes / sommets : extruder, insérer, biseauter (en mode « Région » les faces voisines bougent ensemble, en mode « Individuel » chacune de son côté).
- **Symétrie** (X / Y / Z) : éditer une face, une arête ou un sommet édite aussi son reflet ; les reflets sont mis en évidence.
- **Modificateurs** (Propriétés → Modificateurs), non destructifs : le maillage de base reste modifiable, le résultat est recalculé. Disponibles : **Miroir** (plan réglable, découpe, suivi d'un autre objet), **Réseau** (copies décalées, ou en anneau avec « Cercle »), **Booléen avec…** (combine avec un autre objet). On les réordonne en glissant ; **Appliquer** les « cuit » dans le maillage.
- **Booléens** : dans Propriétés → Booléen, choisissez Union, Différence ou Intersection et cochez le ou les objets. **Aperçu** montre le résultat sans rien changer. Le calcul tourne en arrière-plan, avec progression et possibilité d'annuler.

### 5.2 Générateurs
Chaque générateur crée un objet **déterministe** : *même graine + mêmes paramètres = même objet, sur tous les ordinateurs*.

Disponibles : **Pylône**, **Vaisseau** (coques flèche / coin / brique / marteau / cigare, ailes, panneaux…), **Bâtiment**, **Ville**, **Champ d'astéroïdes**, **Robot**, **Station spatiale** (roue, ossature, noyau), **Débris** (ferraille, épave, satellite mort).

Dans les Propriétés de l'objet : changer un paramètre reconstruit l'objet ; **Style** règle d'un coup tous les paramètres non verrouillés ; **Relancer** tire une nouvelle graine et de nouvelles valeurs ; la **case de verrouillage** d'un paramètre (et celle de la graine) l'exclut de « Relancer ». Éditer le maillage à la main détache l'objet de son générateur.

### 5.3 Matériaux
Propriétés → Matériau : couleur, métal, rugosité, émission, spéculaire, vernis, damier UV, **image** de couleur (PNG). On peut assigner un matériau à l'objet entier ou aux faces sélectionnées. Des **préréglages** sont fournis : métaux (chrome, aluminium, acier, titane, or, cuivre, laiton…), peintures (coque blanche / grise, laques…), plastiques et céramiques, lumières (néon, fenêtres…) et **coques procédurales** (lignes de panneau, usure, saleté : propre, militaire, furtive, cargo usé, endommagée).

### 5.4 Le kit spatial
- **Planètes** : tellurique, géante gazeuse, glace, lune. Relief, océans / tempêtes / fissures, calottes polaires, couleurs, atmosphère, nuages, lumières de villes, anneaux. Le rayon est l'échelle de l'objet.
- **Étoiles** : soleil, naine rouge, géante bleue ; température, intensité, granulation, couronne, lueurs, fantômes, pointes, halo.
- **Lumières** : soleil, ponctuelle, zone (rectangle lumineux, d'un seul côté). Une lumière éclaire dans la direction de son axe −Z ; placez-la et orientez-la avec le gizmo.
- **Volumes** : poches de brume, de fumée ou de nuage (forme, couleur, densité, lueur, bruit).
- Le **monde** (ciel : étoiles et nébuleuse, qui éclaire aussi les objets) se règle dans les Propriétés quand **aucun objet n'est sélectionné**.

### 5.5 Importer et exporter des modèles
- **Fichier → Importer un modèle…** : `.glb`, `.gltf`, `.obj`, `.stl`, `.ply`. L'import tourne en arrière-plan (annulable) et cadre la caméra sur le résultat. Une fenêtre permet de choisir l'unité et l'axe vertical. Matériaux, UV, normales et textures PNG sont repris quand le format les contient ; une note signale ce qui a été ignoré (par exemple une texture JPEG).
- **Fichier → Exporter le modèle…** : glTF / GLB, OBJ (+ `.mtl`), STL, PLY. Une case permet de n'exporter que la sélection.
- **Fichier → Exporter l'image…** : image de la Vue 3D en PNG, Full HD, 4K, 8K ou carré 4K, dessinée par tuiles (faible usage de mémoire). On peut exporter aussi des passes (profondeur, normale…).

## 6. Rendu path-tracé

Espace **Rendu** : panneau **Réglages de rendu** à gauche, **Aperçu du rendu** à droite.

| Réglage | Rôle |
|---|---|
| **Taille de l'image** | résolution finale |
| **Échantillons par pixel** | plus il y en a, moins l'image est bruitée et plus elle est longue |
| **Débruitage** | *Auto* : Intel OIDN s'il est installé, sinon le filtre intégré ; l'image s'affine pendant le calcul |
| **Tracer avec** | *Auto* (carte graphique si possible, sinon processeur), *Carte graphique* ou *Processeur* |

**Lancer le rendu** (`F12`) : l'image s'affine à mesure que les échantillons s'accumulent. **Annuler le rendu** garde l'image déjà calculée. Le menu **Afficher** de l'aperçu montre l'image ou une **passe de données** : profondeur, normale, émission, identifiant d'objet, occlusion ambiante. **Enregistrer l'image** écrit en PNG ce qui est affiché.

À savoir :
- Le **processeur** est plus lent et ne dessine pas encore tout : planètes et anneaux, étoiles, brouillard, volumes et nébuleuse en sont absents. L'application l'indique dans le panneau (« Non dessiné par le processeur : … »). Préférez la carte graphique.
- **Intel OIDN** est une bibliothèque facultative, fournie à part : sans elle, le filtre intégré débruite.

## 7. Composition

Espace **Composition** : un **graphe de nœuds** retouche l'image rendue, en direct. Clic droit (ou « + Ajouter ») pour ajouter un nœud ; glissez d'un port de sortie vers une entrée pour relier ; un lien qui ferait boucler le graphe est refusé. Le graphe de départ : *image → exposition → saturation → sortie* (**Rétablir le graphe** y revient).

Nœuds : **Source** (image ou une passe), **Exposition**, **Saturation**, **Mélange** (fondu, addition, multiplication, écran, soustraction, différence, assombrir, éclaircir, superposition, lumière douce ; masque facultatif), **Lueur** (halo ou traînées), **Courbes**, **Split-toning**, **LUT 3D** (fichier `.cube`), **Vignette**, **Aberration chromatique**, **Grain de pellicule**, **Netteté**, **Flou de profondeur**, **Brouillard de profondeur**, **Masque d'ID**, **Dégradé**, **Peinture** (aplats façon illustration), **Sortie**.

**Looks** : remplacent le graphe par un réglage prêt à l'emploi, annulable, puis modifiable — *Rétro Berkey* (illustration de vaisseau des années 70), *Cinéma hard-surface*, *Mégapole au crépuscule*.

**Exporter** : EXR 16 ou 32 bits (lumière linéaire, hautes lumières conservées), PNG 8 ou 16 bits, JPEG ; case « Avec les passes » pour écrire aussi profondeur, normale, émission, ID et occlusion. L'image est écrite à la taille du rendu.

Il faut d'abord avoir lancé un rendu : sans image source, le panneau l'indique.

## 8. Fichiers et données

- **Projets** : extension `.space3d` (Fichier → Nouveau / Ouvrir / Enregistrer / Enregistrer sous). Le dossier proposé par défaut est `Documents/Space3D`. Les anciens projets s'ouvrent : le format est versionné et migré. Si une ouverture échoue, l'erreur est affichée et rien n'est modifié.
- **Sauvegarde automatique** (Réglages : activer, intervalle en minutes) : si Space3D s'arrête avec des modifications non enregistrées, une fenêtre **Projet à récupérer** propose de les restaurer au prochain lancement.
- **Réglages et disposition** : dossier de configuration de l'utilisateur (`~/.config/space3d` sous Linux, `%APPDATA%\Space3D` sous Windows).
- **Journal** : panneau **Journal**, dans l'espace Rendu (affiche la fin du fichier, avec son emplacement ; bouton Copier). Joignez-le à tout signalement de problème.
- Les opérations longues (ouverture, import, booléens, rendu, export) tournent **hors de l'interface**, avec une progression et un bouton Annuler : la fenêtre reste réactive.

## 9. Accessibilité

**Réglages → Accessibilité** : taille du texte, **contraste élevé**, thème clair, ou **thème du système** (clair / sombre selon le système, et il change avec lui). Le manipulateur de la Vue 3D se pilote au clavier (`Ctrl+flèches`, `Ctrl+Pg↑/Pg↓`, `Ctrl+Début/Fin` pour l'échelle uniforme ; `Maj` pour un grand pas), et un **lecteur d'écran** annonce l'objet, l'outil et chaque pas (Orca sous Linux, NVDA sous Windows). Sous Linux, le lecteur d'écran doit être activé dans les réglages du bureau pour que l'application s'y déclare.

## 10. Dépannage

| Symptôme | Piste |
|---|---|
| L'application ne s'ouvre pas ou se ferme aussitôt | Mettez à jour le pilote graphique. Sous Windows, ouvrez `space3d.log` (dossier du **Journal**) : l'erreur y est écrite, il n'y a pas de console. |
| Rendu très lent | Vérifiez « Tracer avec » : *Carte graphique* ou *Auto*. Réduisez la taille et les échantillons pour un essai. |
| Un objet manque dans le rendu au processeur | Voir la section 6 : planètes, étoiles, brouillard, volumes et nébuleuse ne sont dessinés que par la carte graphique. |
| Le débruitage n'est pas celui d'OIDN | OIDN n'est pas installée : c'est le filtre intégré qui travaille (comportement normal). |
| Projet perdu après un arrêt brutal | Au lancement suivant, acceptez **Projet à récupérer**. |
| Au lancement : « Library libxkbcommon-x11.so could not be loaded » | Installez `libxkbcommon-x11-0` (Debian / Ubuntu) ou `libxkbcommon-x11` (Fedora). |
| L'AppImage ne démarre pas | Vérifiez le droit d'exécution ; sur une distribution ancienne, la bibliothèque système (glibc) peut être trop vieille. |

## 11. Limites connues de cette version

- **Windows** : l'installeur et l'application ont été construits et vérifiés surtout sous Linux ; les essais sous Windows restent limités.
- **Pas de signature de code** : Windows affiche un avertissement à l'installation.
- Après une **édition de topologie** (extrusion, biseau, booléen, miroir, modificateur…), un objet importé perd ses normales d'ombrage et ses UV (retour aux facettes) ; STL et PLY ne portent pas de normales lues.
- Pas d'animation, pas d'import `.fbx`, pas d'association du fichier `.space3d` avec l'application (on ouvre un projet depuis le menu Fichier).
- Les trois scènes d'acceptation du projet (méga-vaisseau sur désert, vaisseau rétro pictural, mégapole au coucher du soleil) ne sont pas encore reproduites de bout en bout.
- Pas de Flatpak ni de RPM ; l'AppImage seul est fourni sous Linux.

## 12. Licence

Space3D est sous licence **PolyForm Noncommercial 1.0.0** : le code est consultable, l'usage **non commercial** est libre. Voir `LICENSE` et `NOTICE`. Les licences des composants tiers sont dans `THIRD_PARTY_LICENSES.txt`, fourni avec l'application. Le statut des images produites avec Space3D reste à préciser (question ouverte du projet).
