# Space3D — textes de l'interface (français). Mêmes clés que en.ftl (test de parité).

## Espaces de travail et panneaux
workspace-model = Modélisation
workspace-scene = Scène
workspace-render = Rendu
workspace-composite = Composition

panel-viewport = Vue 3D
panel-outliner = Hiérarchie
panel-properties = Propriétés
panel-library = Bibliothèque
panel-render-settings = Réglages de rendu
panel-render-preview = Aperçu du rendu
panel-node-graph = Graphe de nœuds
panel-log = Journal

hint-viewport = Vue 3D
hint-outliner = Hiérarchie de la scène.
hint-library = Presets et bibliothèques : arrivent en Step 3.
hint-render-settings = Réglages du rendu path-tracé.
hint-render-preview = Aucun rendu : lancez-le depuis les réglages.
hint-node-graph = Graphe de compositing : clic droit pour ajouter, glisser un port de sortie vers une entrée pour relier.
hint-log = Le journal est écrit dans : { $path }
hint-log-none = Aucun fichier de journal (dossier inaccessible) : les messages vont sur la sortie d'erreur.

reset-layout = Réinitialiser la disposition
viewport-hint = Orbite : clic milieu / Alt+clic · Déplacement : Maj+clic milieu · Zoom : molette · Sélection : clic · Outils : W / E / R · Objet/Face : 1 / 2 · Origine : Début

dock-close-tab = Fermer l'onglet
dock-eject-tab = Détacher l'onglet dans une nouvelle fenêtre
dock-hide-tab-bar = Masquer la barre d'onglets
dock-show-tab-bar = Afficher la barre d'onglets

## Hiérarchie et édition
menu-add = Ajouter
add-child-menu = Ajouter un enfant
prim-group = Groupe
prim-plane = Plan
prim-cube = Cube
prim-cylinder = Cylindre
prim-cone = Cône
prim-sphere = Sphère
prim-torus = Tore
mode-object = Objet
mode-face = Face
tool-move = Déplacer
tool-rotate = Tourner
tool-scale = Échelle
viewport-face-info = { $name } · face { $face }
op-extrude = Extruder
op-inset = Insérer
op-bevel = Biseauter
op-extrude-hint = Pousse la face le long de sa normale (valeur négative : vers l'intérieur)
op-inset-hint = Rétrécit la face dans son contour et ajoute un anneau de faces
op-bevel-hint = Chanfreine les arêtes de la face (largeur mesurée dans les faces voisines)
delete = Supprimer
rename = Renommer
move-to-root = Placer à la racine
empty-scene = Scène vide : ajoutez un objet avec le menu « Ajouter ».
undo = Annuler
redo = Rétablir

cmd-scene-add-node = Ajout d'un nœud
cmd-scene-remove-node = Suppression d'un nœud
cmd-scene-rename-node = Renommage d'un nœud
cmd-scene-set-transform = Modification de transformation
cmd-scene-reparent-node = Déplacement dans la hiérarchie
cmd-other = Modification de la scène

history-hint = { $action } : { $edit } ({ $shortcut })
history-nothing = { $action } : rien à faire
edit-failed = Échec de la modification : { $error }

## Fichiers
menu-file = Fichier
file-new = Nouveau
file-open = Ouvrir…
file-save = Enregistrer
file-save-as = Enregistrer sous…
open-title = Ouvrir un projet
save-as-title = Enregistrer le projet sous
path-label = Chemin du fichier :
projects-found = Projets du dossier :
button-open = Ouvrir
button-save = Enregistrer
button-replace = Remplacer
button-cancel = Annuler
button-discard = Abandonner les modifications
file-exists = Ce fichier existe déjà : il sera remplacé.
unsaved-title = Modifications non enregistrées
unsaved-body = Le projet contient des modifications non enregistrées. Les abandonner ?
untitled = Sans titre
window-title = { $name }{ $mark } — Space3D
open-failed = Échec de l'ouverture : { $error }
save-failed = Échec de l'enregistrement : { $error }
default-file-stem = sans-titre
file-import = Importer un modèle…
file-export = Exporter le modèle…
import-title = Importer un modèle
export-title = Exporter le modèle
button-import = Importer
button-export = Exporter
model-formats = Formats : .glb, .gltf, .obj (selon l'extension du fichier)
import-failed = Échec de l'importation : { $error }
export-failed = Échec de l'exportation : { $error }
import-done = { $file } importé : { $meshes } objets, { $faces } faces.
import-note-split =  { $count } objet(s) non « manifold » : faces conservées séparées.
import-note-dropped =  { $count } face(s) dégénérée(s) ignorée(s).
export-done = { $file } exporté : { $meshes } maillages, { $faces } faces.
cmd-scene-import = Importation

## Réglages et récupération
settings-button = Réglages
settings-title = Réglages
settings-language = Langue
language-auto = Langue du système
settings-autosave = Sauvegarde automatique
settings-autosave-minutes = Intervalle (minutes)
button-close = Fermer
recovery-title = Projet à récupérer
recovery-body = Space3D s'est arrêté avec des modifications non enregistrées. Les récupérer ?
recovery-restore = Récupérer
recovery-ignore = Ignorer

hint-properties = Sélectionnez un objet pour voir ses propriétés.
props-not-a-mesh = Ce n'est pas un maillage : pas de modificateurs.
props-modifiers = Modificateurs
props-add-modifier = + Ajouter un modificateur
props-no-modifiers = Aucun modificateur : le maillage est affiché tel quel.
props-modifiers-hint = Non destructifs : le maillage de base reste modifiable, le résultat est recalculé.
modifier-mirror = Miroir
modifier-array = Réseau
modifier-mirror-hint = Ajoute le reflet du maillage par rapport à un plan passant par l'origine de l'objet
modifier-array-hint = Répète le maillage le long d'un décalage
modifier-enabled = Actif
modifier-axis = Axe
modifier-merge = Souder au plan
modifier-merge-hint = Soude les sommets proches du plan et supprime les faces posées dessus
modifier-merge-distance = Distance
modifier-count = Nombre
modifier-relative = Relatif
modifier-relative-hint = Décalage en multiple de la taille du maillage (1 = les copies se touchent)
modifier-constant = Constant
modifier-constant-hint = Décalage en unités de l'objet, ajouté au décalage relatif
modifier-move-up = Monter dans la pile
modifier-move-down = Descendre dans la pile
modifier-remove = Supprimer le modificateur
modifier-skipped = Ignoré : il ne s'applique pas à ce maillage.
cmd-scene-edit-modifiers = Modification des modificateurs
cmd-scene-edit-mesh = Modification du maillage
props-boolean = Booléen
props-boolean-hint = Combine cet objet avec un autre. Le second objet est supprimé et les modificateurs de celui-ci sont appliqués.
props-boolean-with = Avec
props-boolean-choose = Choisir un objet…
props-boolean-apply = Appliquer
props-boolean-no-tool = Aucun autre maillage dans la scène.
boolean-union = Union
boolean-difference = Différence
boolean-intersection = Intersection
boolean-union-hint = Fusionne les deux objets en un seul volume
boolean-difference-hint = Creuse cet objet avec la forme du second
boolean-intersection-hint = Ne garde que le volume commun aux deux objets
cmd-scene-boolean = Booléen

# Matériaux (P2.7)
mat-title = Matériau
mat-new = + Nouveau
mat-new-hint = Crée un matériau et l'assigne à l'objet (ou à la face sélectionnée)
mat-object = Objet
mat-face = Face { $face }
mat-none = (Aucun)
mat-inherit = (Comme l'objet)
mat-empty = Aucun matériau : choisissez-en un dans la liste ou créez-en un.
mat-name = Nom
mat-color = Couleur
mat-metallic = Métal
mat-roughness = Rugosité
mat-emission = Émission
mat-strength = Intensité
mat-checker = Damier UV
mat-checker-hint = Affiche un damier sur les UV triplanaires (projection par boîte, en unités de l'objet) pour contrôler le mappage
mat-uv-scale = Échelle UV
mat-delete = Supprimer
mat-delete-hint = Supprime le matériau de la bibliothèque : tout ce qui l'utilise retrouve l'aspect par défaut
mat-uses = Utilisations : { $count }
mat-default-name = Matériau { $number }
mat-specular = Spéculaire
mat-specular-hint = Réflectance des matériaux non métalliques face à la caméra (0,5 = 4 %, plastique, peinture)
mat-clearcoat = Vernis
mat-clearcoat-hint = Couche brillante transparente sur la surface (laque, peinture de carrosserie)
mat-coat-roughness = Rugosité du vernis
mat-presets = Préréglages
mat-presets-hint = Crée un matériau à partir d'un préréglage et l'assigne à l'objet (ou à la face sélectionnée)
mat-cat-metal = Métaux
mat-cat-paint = Peintures
mat-cat-polymer = Plastiques et céramiques
mat-cat-emissive = Lumières
mat-preset-chrome = Chrome
mat-preset-polished-aluminium = Aluminium poli
mat-preset-brushed-aluminium = Aluminium brossé
mat-preset-steel = Acier
mat-preset-gunmetal = Acier sombre (gunmetal)
mat-preset-titanium = Titane
mat-preset-gold = Or
mat-preset-copper = Cuivre
mat-preset-brass = Laiton
mat-preset-hull-white = Coque blanche
mat-preset-hull-grey = Coque grise
mat-preset-safety-orange = Orange sécurité
mat-preset-matte-black = Noir mat
mat-preset-lacquer-red = Laque rouge
mat-preset-lacquer-blue = Laque bleue
mat-preset-lacquer-black = Laque noire
mat-preset-white-plastic = Plastique blanc
mat-preset-rubber = Caoutchouc
mat-preset-white-ceramic = Céramique blanche
mat-preset-neon-cyan = Néon cyan
mat-preset-window-orange = Fenêtre orange
mat-preset-warm-white = Blanc chaud
mat-preset-alert-red = Rouge alerte
mat-preset-screen-green = Écran vert
mat-cat-hull = Coques procédurales
mat-hull = Coque procédurale
mat-hull-hint = Plaques, lignes de panneau, usure et saleté calculées sur la surface, sans texture
mat-hull-plates = Lignes de panneau
mat-hull-plates-hint = Rainures entre les plaques (0 = aucune)
mat-hull-plate-size = Taille des plaques
mat-hull-plate-size-hint = Côté d'une plaque, en unités locales de l'objet
mat-hull-line-width = Largeur des lignes
mat-hull-variation = Variation
mat-hull-variation-hint = Chaque plaque a un ton et un brillant un peu différents
mat-hull-wear = Usure
mat-hull-wear-hint = Peinture écaillée jusqu'au métal nu, surtout le long des bords de plaques
mat-hull-dirt = Saleté
mat-hull-dirt-hint = Crasse et coulures, accumulées dans les lignes de panneau
mat-hull-seed = Graine
mat-preset-hull-clean-white = Coque propre blanche
mat-preset-hull-military-grey = Coque militaire grise
mat-preset-hull-stealth-black = Coque furtive noire
mat-preset-hull-worn-freighter = Cargo usé
mat-preset-hull-battle-damaged = Coque endommagée au combat
mat-preset-hull-orange-industrial = Coque industrielle orange
mat-cat-windows = Fenêtres et bandes lumineuses
mat-emap = Carte d'émission
mat-emap-hint = Limite la lueur à des fenêtres ou des bandes, calculées sur la surface, sans texture
mat-emap-pattern = Motif
mat-emap-pattern-solid = Uniforme
mat-emap-pattern-bands = Bandes
mat-emap-pattern-windows = Fenêtres
mat-emap-cell-size = Taille de cellule
mat-emap-cell-size-hint = Hauteur d'une rangée de fenêtres ou période des bandes, en unités locales de l'objet
mat-emap-aspect = Rapport largeur / hauteur
mat-emap-aspect-hint = Largeur d'une cellule de fenêtre divisée par sa hauteur
mat-emap-fill = Remplissage
mat-emap-fill-hint = Taille de la fenêtre (ou de la bande) en fraction de sa cellule
mat-emap-lit = Allumées
mat-emap-lit-hint = Part des fenêtres (ou des rangées de bande) qui sont allumées
mat-emap-variation = Variation
mat-emap-variation-hint = Chaque fenêtre allumée a une luminosité un peu différente
mat-preset-windows-orange = Fenêtres orange
mat-preset-windows-warm-dense = Fenêtres blanc chaud, serrées
mat-preset-windows-cool-sparse = Fenêtres bleutées, éparses
mat-preset-strip-orange = Bande lumineuse orange
mat-preset-strip-cyan = Bande lumineuse cyan
cmd-scene-add-material = Ajouter un matériau
cmd-scene-set-material = Modifier un matériau
cmd-scene-assign-material = Assigner un matériau
cmd-scene-remove-material = Supprimer un matériau

# Générateurs (P3.1)
menu-generators = Générateurs
gen-title = Générateur
gen-hint = Modifier un paramètre reconstruit l'objet ; modifier le maillage à la main le détache de son générateur.
gen-style = Style
gen-style-hint = Règle tous les paramètres non verrouillés sur un style ; la graine ne change pas
gen-seed = Graine
gen-seed-hint = Même graine + mêmes paramètres = même objet, sur toutes les machines
gen-reroll = Relancer
gen-reroll-hint = Nouvelle graine et nouvelles valeurs pour tous les paramètres non verrouillés
gen-lock-hint = Verrouillé : « Relancer » ne change pas cette valeur
gen-unknown = Générateur inconnu : { $id }
cmd-scene-generate = Modifier un générateur
gen-pylon = Pylône
gen-pylon-tiers = Étages
gen-pylon-base-width = Largeur de base
gen-pylon-tier-height = Hauteur d'étage
gen-pylon-taper = Effilement
gen-pylon-twist = Torsion (°)
gen-pylon-shape = Forme
gen-pylon-shape-box = Boîte
gen-pylon-shape-round = Rond
gen-pylon-shape-mixed = Mixte
gen-pylon-fins = Ailettes
gen-ship = Vaisseau
gen-ship-hull = Coque
gen-ship-hull-dart = Flèche
gen-ship-hull-wedge = Coin
gen-ship-hull-brick = Brique
gen-ship-hull-hammer = Marteau
gen-ship-hull-cigar = Cigare
gen-ship-length = Longueur
gen-ship-beam = Largeur (ratio)
gen-ship-depth = Épaisseur (ratio)
gen-ship-sections = Sections
gen-ship-chamfer = Chanfrein
gen-ship-bluntness = Nez émoussé
gen-ship-irregularity = Irrégularité
gen-ship-wings = Ailes
gen-ship-wings-none = Aucune
gen-ship-wings-straight = Droites
gen-ship-wings-swept = En flèche
gen-ship-wings-delta = Delta
gen-ship-wing-span = Envergure
gen-ship-engines = Moteurs
gen-ship-engine-size = Taille des moteurs
gen-ship-bridge = Passerelle
gen-ship-panels = Panneaux
gen-ship-windows = Hublots
gen-ship-antennas = Antennes
gen-ship-lights = Feux de navigation
gen-building = Bâtiment
gen-building-kind = Type
gen-building-kind-tower = Tour
gen-building-kind-arch = Arche
gen-building-kind-bridge = Pont
gen-building-kind-blocks = Blocs modulaires
gen-building-width = Largeur
gen-building-height = Hauteur
gen-building-modules = Modules
gen-building-taper = Effilement
gen-building-irregularity = Irrégularité
gen-building-bands = Bandeaux et passerelles
gen-building-windows = Fenêtres
gen-building-beacons = Balises
gen-city = Ville
gen-city-blocks = Blocs par côté
gen-city-lots = Parcelles par côté de bloc
gen-city-variants = Modèles de bâtiments
gen-city-lot-size = Taille d'une parcelle
gen-city-street-width = Largeur des rues
gen-city-min-height = Bâtiments les plus bas
gen-city-max-height = Bâtiments les plus hauts
gen-city-vacancy = Parcelles vides
gen-asteroids = Champ d'astéroïdes
gen-asteroids-shape = Forme
gen-asteroids-shape-belt = Ceinture
gen-asteroids-shape-cloud = Nuage
gen-asteroids-count = Nombre de rochers
gen-asteroids-radius = Rayon
gen-asteroids-inner = Rayon intérieur (ceinture)
gen-asteroids-thickness = Épaisseur / aplatissement
gen-asteroids-min-size = Plus petits rochers
gen-asteroids-max-size = Plus gros rochers
gen-asteroids-clumping = Amas
gen-asteroids-elongation = Allongement
gen-asteroids-roughness = Rugosité
gen-asteroids-variants = Modèles de rochers
gen-robot = Robot
gen-robot-kind = Type
gen-robot-kind-humanoid = Humanoïde
gen-robot-kind-mech = Mécha
gen-robot-kind-drone = Drone
gen-robot-height = Hauteur
gen-robot-bulk = Corpulence
gen-robot-head = Tête
gen-robot-head-dome = Dôme
gen-robot-head-box = Boîte
gen-robot-head-visor = Visière
gen-robot-head-cyclops = Cyclope
gen-robot-hands = Mains
gen-robot-hands-fists = Poings
gen-robot-hands-claws = Pinces
gen-robot-hands-cannons = Canons
gen-robot-limbs = Pattes / bras de rotor
gen-robot-armor = Blindage
gen-robot-details = Détails
gen-robot-asymmetry = Asymétrie
gen-robot-lights = Lumières
gen-preset-ship-military = Militaire
gen-preset-ship-cargo = Cargo
gen-preset-ship-sleek = Élégant / rétro
gen-preset-ship-alien = Alien
surface-hull = Coque
surface-trim = Panneaux et détails
surface-window = Hublots lumineux
surface-port = Feu de bâbord
surface-starboard = Feu de tribord
surface-glow = Lueur des moteurs
surface-beacon = Balise

# Greebles / kitbash (P3.2)
greeble-title = Greebles
greeble-hint = Sème des pièces (boîtes, tuyaux, grilles, antennes) sur la surface. Même graine + mêmes réglages = même résultat ; la graine avance après chaque application.
greeble-face = Face choisie
greeble-face-hint = Seulement sur la face sélectionnée dans le viewport (mode Face)
greeble-whole = Tout l'objet
greeble-whole-hint = Sur toutes les faces de l'objet
greeble-style = Style
greeble-density = Densité
greeble-density-hint = Nombre moyen de pièces par unité d'aire
greeble-min-size = Taille min
greeble-max-size = Taille max
greeble-size-hint = Largeur d'une pièce, en unités locales de l'objet
greeble-seed = Graine
greeble-apply = Semer
greeble-style-mixed = Mixte
greeble-style-blocks = Blocs
greeble-style-pipes = Tuyaux
greeble-style-vents = Grilles
greeble-style-antennas = Antennes

# World: starfield and nebula (P4.1)
cmd-scene-set-world = Modifier le monde
world-title = Monde
world-hint = Le ciel autour de la scène : étoiles et nébuleuse. Il éclaire aussi les objets.
world-seed = Graine
world-seed-hint = Même graine + mêmes réglages = même ciel, sur toutes les machines
world-reroll = Relancer
world-reroll-hint = Nouvelle graine et nouvelle palette ; les autres réglages ne changent pas
world-reset = Par défaut
world-reset-hint = Rétablit tous les réglages du monde
world-star-density = Densité d'étoiles
world-star-brightness = Éclat des étoiles
world-nebula-amount = Nébuleuse
world-nebula-scale = Taille des nuages
world-nebula-glow = Lueur des cœurs
world-palette = Palette
world-palette-hint = Les trois couleurs entre lesquelles la nébuleuse se fond
world-light = Éclairage du ciel
world-light-hint = Force avec laquelle le ciel éclaire les objets (1 = comme il se voit, 0 = aucun)

# Planètes (P4.2)
cmd-scene-set-planet = Modifier la planète
menu-planets = Planètes
planet-kind-terrestrial = Planète tellurique
planet-kind-gas = Géante gazeuse
planet-kind-ice = Planète de glace
planet-title = Planète
planet-hint = Une planète procédurale. Son rayon est l'échelle de l'objet : redimensionnez-la avec le manipulateur.
planet-kind = Type
planet-kind-hint = Changer de type rétablit les couleurs habituelles de ce type
planet-seed = Graine
planet-seed-hint = Même graine + mêmes réglages = même planète, sur toutes les machines
planet-reroll = Relancer
planet-reroll-hint = Nouvelle graine et nouvelles couleurs ; les autres réglages restent
planet-scale = Taille des détails
planet-scale-hint = Taille des continents, des bandes ou des plaques (plus haut = plus petit)
planet-relief-terrestrial = Relief
planet-relief-gas = Turbulence
planet-relief-ice = Relief
planet-coverage-terrestrial = Océans
planet-coverage-gas = Tempêtes
planet-coverage-ice = Fissures
planet-caps = Calottes polaires
planet-caps-hint = Taille des calottes de glace aux pôles
planet-palette = Couleurs
planet-palette-terrestrial = Océan, plaines, hauteurs
planet-palette-gas = Bande claire, bande sombre, tempête
planet-palette-ice = Glace, fissures, givre
planet-atmosphere = Atmosphère
planet-atmosphere-hint = Épaisseur du halo autour de la planète (0 = aucune)
planet-atmosphere-colour = Couleur de l'atmosphère
planet-clouds = Nuages
planet-clouds-hint = Part de la planète couverte de nuages (0 = ciel dégagé)
planet-city-lights = Lumières des villes
planet-city-lights-hint = Éclat des villes sur la face nuit, sur la terre ferme
planet-kind-moon = Lune
planet-relief-moon = Profondeur des cratères
planet-coverage-moon = Plaines sombres
planet-palette-moon = Hauts plateaux, plaines, bords de cratères
planet-ring = Anneaux
planet-ring-hint = Opacité des anneaux (0 = aucun). Ils suivent l'équateur : inclinez la planète pour les incliner.
planet-ring-inner = Bord intérieur
planet-ring-outer = Bord extérieur
planet-ring-radius-hint = Distance au centre, en rayons de la planète
planet-ring-colour = Couleur des anneaux
cmd-scene-set-star = Modifier l'étoile
menu-stars = Étoiles
star-kind-sun = Soleil
star-kind-red-dwarf = Naine rouge
star-kind-blue-giant = Géante bleue
star-title = Étoile
star-hint = Une étoile procédurale. Son rayon est l'échelle de l'objet : redimensionnez-la avec le manipulateur.
star-seed = Graine
star-seed-hint = Même graine + mêmes réglages = même étoile et mêmes lueurs, sur toutes les machines
star-reroll = Relancer
star-reroll-hint = Nouvelle graine (autres granules, autres fantômes) ; les réglages restent
star-temperature = Température
star-temperature-hint = Température de surface : rouge-orangé au-dessous de 3 500 K, blanc vers 6 000 K, bleu au-delà de 10 000 K
star-intensity = Intensité
star-intensity-hint = Éclat de l'étoile et de ses lueurs
star-granulation = Granulation
star-granulation-hint = Contraste de la surface bouillonnante (granules et taches froides)
star-corona = Couronne
star-corona-hint = Taille et force de la lueur diffuse autour de l'étoile
star-flare-title = Lueurs d'objectif
star-flare = Force des lueurs
star-flare-hint = Intensité globale des lueurs d'objectif (0 = aucune). Elles s'estompent quand l'étoile est cachée.
star-ghosts = Fantômes
star-ghosts-hint = Reflets disposés sur la ligne qui joint le centre de l'écran à l'étoile
star-streaks = Pointes
star-streaks-hint = Nombre de traits de diffraction (2 = une croix)
star-streak-length = Longueur des pointes
star-halo = Anneau
star-halo-hint = Force de l'anneau lumineux autour de l'étoile
star-dispersion = Franges colorées
star-dispersion-hint = Séparation des couleurs sur l'anneau et les fantômes

# Lights and camera lens (P5.4)
cmd-scene-set-light = Modifier la lumière
cmd-scene-set-volume = Modifier le volume
cmd-scene-set-lens = Modifier l'objectif
menu-lights = Lumières
light-kind-sun = Soleil
light-kind-point = Lumière ponctuelle
light-kind-area = Lumière zone
light-title = Lumière
light-hint = Se place et s'oriente avec le manipulateur : elle éclaire dans la direction de son axe −Z. Elle s'ajoute à la lumière du ciel ; les 8 premières lumières de la scène éclairent la vue (pas d'ombres portées pour l'instant).
light-kind = Type
light-color = Couleur
light-intensity = Intensité
light-intensity-hint = Soleil : force de la lumière reçue. Ponctuelle et zone : force à 1 unité de distance, qui diminue avec le carré de la distance.
light-size-sun = Diamètre apparent
light-size-sun-hint = En degrés. Plus il est grand, plus les reflets sont larges et doux (le vrai Soleil : 0,5°).
light-size-point = Rayon
light-size-point-hint = Rayon de la boule lumineuse, en unités de scène : plus il est grand, plus les reflets sont larges.
light-width = Largeur
light-height = Hauteur
light-area-hint = Un rectangle lumineux, d'un seul côté : celui vers lequel il est orienté.
lens-title = Caméra
lens-hint = L'objectif de la vue : focale, ouverture, mise au point. Une unité de scène vaut un mètre.
lens-focal = Focale
lens-focal-hint = En millimètres (capteur 36 × 24 mm). Plus elle est longue, plus le champ est étroit.
lens-fov = Champ vertical : { $degrees }°
lens-dof = Profondeur de champ
lens-dof-hint = Floute ce qui est hors de la zone de netteté. Plus visible avec une longue focale et une grande ouverture.
lens-fstop = Ouverture
lens-fstop-hint = Nombre d'ouverture f/N : plus il est petit, plus le flou est fort.
lens-auto-focus = Netteté sur la cible
lens-auto-focus-hint = Met au point sur le point autour duquel la caméra tourne.
lens-focus = Distance de netteté
lens-focus-hint = En unités de scène (mètres), quand la netteté sur la cible est désactivée.
lens-reset = Réinitialiser l'objectif

# Fog (P5.5)
cmd-scene-set-fog = Modifier le brouillard
fog-title = Brouillard
fog-hint = Une brume qui s'épaissit près du sol et s'éclaircit en hauteur. Une unité de scène vaut un mètre.
fog-enabled = Brouillard
fog-enabled-hint = Voile les objets lointains, plus vite près du sol. Éteint, l'image est exactement la même qu'avant.
fog-color = Couleur
fog-visibility = Visibilité
fog-visibility-hint = Distance, en unités de scène, à laquelle 98 % de la lumière est perdue en regardant à l'horizontale au niveau du sol.
fog-height = Hauteur
fog-height-hint = Épaisseur de la couche : la brume est 2,7 fois moins dense à chaque fois que l'on monte de cette hauteur. Une très grande valeur donne un brouillard uniforme.
fog-base = Altitude du sol
fog-base-hint = Altitude à laquelle la brume est la plus dense.
fog-glow = Lueur
fog-glow-hint = La brume s'éclaire du côté de la lumière principale du monde (0 = brume simple).
fog-sky = Voile sur le ciel
fog-sky-hint = Part de la brume qui recouvre aussi le ciel et ses étoiles (0 = ciel net derrière la brume).
fog-rays = Rayons de lumière
fog-rays-hint = Part de la lueur que les ombres de la lumière principale coupent : les trouées dans les ombres dessinent des rayons dans la brume (0 = aucun). Demande les ombres (Propriétés → Ombres) et de la lueur.
fog-noise = Nuages de brume
fog-noise-hint = Profondeur du bruit qui module la densité : 0 = brume uniforme, 1 = nuages avec des trouées. Visible dans le viewport (marche de rayon, un peu de grain) et dans le rendu par chemins.
fog-noise-scale = Taille des nuages
fog-noise-scale-hint = Taille d'une cellule de bruit, en unités de la scène : les plus grands nuages font quelques cellules.
fog-noise-octaves = Détail
fog-noise-octaves-hint = Nombre de couches de bruit, chacune deux fois plus fine (1 à 5).
fog-noise-seed = Graine des nuages
fog-noise-seed-hint = Un autre nombre, un autre motif de nuages.
fog-reset = Réinitialiser le brouillard

# Shadows (P6.1)
cmd-scene-set-shadows = Modifier les ombres
shadow-title = Ombres
shadow-hint = Ombres portées par les objets sous la lumière principale du monde, en cascades : nettes près de la caméra, plus larges au loin.
shadow-enabled = Ombres
shadow-enabled-hint = Éteintes, l'image est exactement la même qu'avant. Les planètes et les étoiles ne projettent pas d'ombre.
shadow-resolution = Résolution
shadow-resolution-hint = Côté d'une carte d'ombre, en texels. Plus grand = ombres plus nettes, plus de mémoire.
shadow-cascades = Cascades
shadow-cascades-hint = Nombre de tranches de la vue qui ont chacune leur carte (1 à 4). Plus il y en a, plus les ombres proches sont nettes.
shadow-distance = Portée
shadow-distance-hint = Distance, en unités de scène, jusqu'où l'on voit des ombres. 0 = automatique : elle suit le zoom.
shadow-strength = Intensité
shadow-strength-hint = 1 = la lumière principale est entièrement bloquée à l'ombre ; moins = ombres plus claires.
shadow-softness = Douceur
shadow-softness-hint = Largeur du bord de l'ombre (0 = net).
shadow-bias = Décalage
shadow-bias-hint = Corrige les ombres parasites sur les surfaces (en texels). Trop grand décolle l'ombre de son objet.
shadow-reset = Réinitialiser les ombres

# Ambient occlusion (P6.2)
cmd-scene-set-ao = Modifier l'occlusion ambiante
cmd-scene-set-post = Modifier le post-traitement
cmd-scene-set-compositing = Modifier le graphe de compositing
ao-title = Occlusion ambiante
ao-hint = Assombrit les creux et les contacts où les surfaces se rejoignent, comme si le ciel y était caché. Calculée à partir de la profondeur de la vue.
ao-enabled = Occlusion ambiante
ao-enabled-hint = Éteinte, l'image est exactement la même qu'avant. Le ciel et les sources de lumière ne sont pas assombris.
ao-radius = Rayon
ao-radius-hint = Distance, en unités de scène, jusqu'où un objet assombrit encore une surface. 0 = automatique : elle suit le zoom.
ao-intensity = Intensité
ao-intensity-hint = Force de l'assombrissement (1 = naturel, 0 = aucun).
ao-quality = Qualité
ao-quality-hint = Échantillons par pixel (1 à 3). Plus = plus lisse, plus lent.
ao-reset = Réinitialiser l'occlusion ambiante

# Post-traitement (P6.3)
post-title = Post-traitement
post-hint = Le bloom fait rayonner les zones brillantes ; l'anticrénelage temporel lisse les bords et le grain des autres effets en mélangeant les images successives.
post-bloom = Bloom
post-bloom-hint = Les zones brillantes rayonnent. Éteint, rien n'est dessiné pour lui. La vue n'est pas en HDR : seul ce qui atteint le seuil à l'écran rayonne.
post-threshold = Seuil
post-threshold-hint = Luminosité à partir de laquelle un pixel commence à rayonner (0 = tout, 1 = seulement le blanc pur).
post-intensity = Intensité
post-intensity-hint = Force du rayonnement (0 = aucun).
post-radius = Rayon
post-radius-hint = Jusqu'où le rayonnement s'étale : un halo serré à 0, un voile sur une grande partie de la vue à 1.
post-taa = Anticrénelage temporel
post-taa-hint = Lisse les bords et calme le grain de l'occlusion ambiante et des rayons de lumière. Éteint, l'image est exactement la même qu'avant. Ce qui bouge peut laisser une courte traînée.
post-feedback = Historique
post-feedback-hint = Part des images précédentes conservée. Plus = plus stable, mais une traînée plus longue derrière ce qui bouge.
post-reset = Réinitialiser le post-traitement

image-export-menu = Exporter l'image…
image-export-title = Exporter l'image
image-export-size = Résolution :
image-export-hint = L'image est dessinée par tuiles et écrite en PNG au fur et à mesure : la mémoire utilisée est celle d'une tuile, pas de l'image. Chaque pixel est la moyenne de 8 échantillons (anticrénelage) ; l'ombrage, l'occlusion, le brouillard et le bloom sont ceux de la vue.
image-export-button = Exporter l'image
image-size-hd = Full HD
image-size-4k = 4K UHD
image-size-8k = 8K UHD
image-size-square = Carré 4K
image-export-progress = Export de l'image : { $percent } %
image-export-done = Image { $file } exportée ({ $width } × { $height }).
image-export-failed = Échec de l'export de l'image : { $error }
image-export-cancelled = Export de l'image annulé.
image-export-passes = Images à exporter :
image-pass-beauty = Image finale
image-pass-beauty-hint = L'image telle qu'elle est vue : PNG 8 bits, anticrénelée.
image-pass-depth = Profondeur
image-pass-depth-hint = Distance de la surface le long de l'axe de la caméra : PNG gris 16 bits, logarithmique de 0,001 à 10¹² unités (blanc = rien).
image-pass-normal = Normales
image-pass-normal-hint = Normale en repère monde, n × 0,5 + 0,5 en RGB ; transparent là où rien n'est dessiné. Sans anticrénelage.
image-pass-emission = Émission
image-pass-emission-hint = La seule lumière émise par les surfaces (fenêtres allumées, bandes lumineuses, étoiles, lumières de villes), en sRVB.
image-pass-id = Identifiants d'objets
image-pass-id-hint = Numéro du nœud + 1 sur 24 bits (rouge = octet de poids faible) ; transparent là où rien n'est dessiné. Sans anticrénelage : pour fabriquer des masques.
image-pass-ao = Occlusion ambiante
image-pass-ao-hint = L'occlusion seule, gris sRVB (blanc = non occulté), même si elle est désactivée dans la vue. Les passes sont écrites à côté de l'image : nom.depth.png, nom.normal.png…

# Volumes of haze (P7.3)
menu-volumes = Volumes
volume-shape-sphere = Sphère de brume
volume-shape-box = Boîte de brume
volume-title = Volume de brume
volume-hint = Une poche de brume, de fumée ou de nuage. Placez-la, mettez-la à l'échelle et tournez-la avec le manipulateur : une sphère étirée est un ellipsoïde, une boîte étirée un bloc quelconque. Dessinée par le traceur de chemins seulement ; la vue 3D en montre le contour.
volume-shape = Forme
volume-color = Couleur
volume-color-hint = Part de la lumière que le milieu diffuse, par canal : blanc diffuse tout (nuage), sombre absorbe surtout (fumée).
volume-density = Densité
volume-density-hint = Opacité par unité de scène : 0,05 est une brume légère, 1 un nuage dense sur une unité.
volume-glow = Lueur
volume-glow-hint = Le milieu renvoie sa lumière vers l'avant, vers l'observateur quand il regarde face à la lumière (0 = uniformément dans toutes les directions).
volume-edge = Bord adouci
volume-edge-hint = Part du rayon sur laquelle la densité s'éteint en approchant de la surface : 0 = bord net, 1 = dégradé depuis le centre.
volume-noise = Bruit
volume-noise-hint = Profondeur du bruit qui module la densité dans le volume : 0 = milieu uniforme, 1 = poches et trouées. Le motif suit le volume quand on le déplace, le tourne ou le met à l'échelle.
volume-noise-scale = Taille des poches
volume-noise-scale-hint = Taille d'une cellule de bruit, en unités de la scène : les plus grandes poches font quelques cellules.
volume-noise-octaves = Détail
volume-noise-octaves-hint = Nombre de couches de bruit, chacune deux fois plus fine (1 à 5).
volume-noise-seed = Graine du bruit
volume-noise-seed-hint = Un autre nombre, un autre motif.

render-size = Taille de l'image
render-samples = Échantillons par pixel
render-samples-hint = Plus il y en a, moins l'image est bruitée, et plus elle est longue à calculer.
render-denoise = Débruitage
render-denoise-hint = Auto : Intel OIDN s'il est installé, sinon le filtre intégré. Le débruitage suit le rendu : l'image s'affine pendant qu'elle se calcule.
render-denoise-off = Désactivé
render-denoise-auto = Auto (OIDN, sinon filtre intégré)
render-denoise-oidn = Intel OIDN
render-denoise-atrous = Filtre intégré (à-trous)
render-atrous-samples = Filtre intégré jusqu'à
render-atrous-samples-hint = Le filtre intégré aide les premiers échantillons mais efface du détail ensuite : au-delà de ce nombre d'échantillons par pixel, l'image brute est affichée. Sans effet sur OIDN.
render-start = Lancer le rendu
render-cancel = Annuler le rendu
render-empty = Aucun rendu : lancez-le depuis le panneau des réglages.
render-idle = Prêt.
render-progress = { $done } / { $total } échantillons ({ $percent } %)
render-shown-denoised = Image débruitée : { $backend } ({ $device })
render-shown-raw = Image brute (non débruitée)
render-atrous-name = filtre intégré
render-failed = Le rendu a échoué : { $error }
render-view = Afficher
render-view-hint = L'image, ou une passe de données du traceur (même conventions que les passes du viewport) : profondeur, normale, émission, identifiant de nœud, occlusion ambiante tracée. Les passes montrent la scène et la caméra du dernier rendu lancé.
render-view-image = Image
render-view-depth = Profondeur
render-view-normal = Normale
render-view-emission = Émission
render-view-id = ID
render-view-ao = Occlusion
render-device = Tracer avec
render-device-hint = Auto : la carte graphique quand elle sait faire tourner le traceur, sinon le processeur. Le processeur est plus lent et ne dessine ni les planètes, ni les étoiles, ni le brouillard, ni les volumes, ni la nébuleuse, ni les couches de surface (vernis, coque, damier, motifs d'émission).
render-device-auto = Auto
render-device-gpu = Carte graphique
render-device-cpu = Processeur
render-oidn-device = Dispositif OIDN
render-oidn-device-hint = Où Intel OIDN débruite. Auto : la première carte graphique qu'il sait piloter, sinon le processeur (une carte qui échoue passe la main au processeur). Carte graphique : une carte seulement, sinon le filtre intégré.
render-oidn-device-auto = Auto
render-oidn-device-cpu = Processeur
render-oidn-device-gpu = Carte graphique
render-save = Enregistrer l'image
render-save-hint = Enregistre en PNG l'image affichée (le rendu, débruité tel que montré, ou la passe à l'écran). Un nom relatif va dans le dossier des projets.
render-save-path = Nom du fichier
render-preparing = Préparation de la scène…
render-on-cpu = Tracé par le processeur.
render-limit-planets = Non dessiné par le processeur : planètes et anneaux.
render-limit-stars = Non dessiné par le processeur : étoiles.
render-limit-fog = Non dessiné par le processeur : brouillard.
render-limit-volumes = Non dessiné par le processeur : volumes.
render-limit-nebula = Non dessinée par le processeur : la nébuleuse (le ciel reste uni).
render-limit-layers = Simplifié par le processeur : vernis, coque, damier et motifs d'émission.

# Compositeur (P8.1)
panel-composite-preview = Aperçu du compositing
hint-composite-preview = Image composée, en direct.
composite-empty = Rien à composer : lancez d'abord un rendu (espace Rendu).
composite-busy = Évaluation…
composite-reset = Rétablir le graphe
composite-reset-hint = Remplace le graphe par le graphe de départ (image → exposition → saturation → sortie).
composite-stops = Diaphragmes
composite-amount = Saturation
composite-mode = Mode
composite-factor = Force
composite-source-name = Source
composite-source-image = Image
composite-source-depth = Profondeur
composite-source-normal = Normale
composite-source-emission = Émission
composite-source-id = ID
composite-source-ao = Occlusion
composite-add = + Ajouter
composite-delete = Supprimer le nœud
composite-cycle = Lien refusé : il ferait boucler le graphe.
composite-node-source = Image
composite-node-exposure = Exposition
composite-node-saturation = Saturation
composite-node-mix = Mélange
composite-node-output = Sortie
composite-blend-mix = Fondu
composite-blend-add = Addition
composite-blend-multiply = Multiplication
composite-blend-screen = Écran
composite-threshold = Seuil
composite-intensity = Intensité
composite-size = Taille
composite-angle = Angle (°)
composite-directions = Traînées
composite-tint = Teinte
composite-node-glare = Lueur
composite-glare-bloom = Halo (bloom)
composite-glare-streaks = Traînées
