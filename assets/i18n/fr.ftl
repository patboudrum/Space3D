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
hint-render-settings = Réglages du rendu temps réel et path tracing : Step 6-7.
hint-render-preview = Image rendue : arrive en Step 7.
hint-node-graph = Compositeur par nœuds : arrive en Step 8.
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
