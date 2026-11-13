# Space3D — interface texts (English). Same keys as fr.ftl (parity test).

## Workspaces and panels
workspace-model = Modeling
workspace-scene = Scene
workspace-render = Render
workspace-composite = Compositing

panel-viewport = 3D View
panel-outliner = Outliner
panel-properties = Properties
panel-library = Library
panel-render-settings = Render settings
panel-render-preview = Render preview
panel-node-graph = Node graph
panel-log = Log

hint-viewport = 3D view
hint-outliner = Scene hierarchy.
hint-library = Presets and libraries: coming in Step 3.
hint-render-settings = Real-time and path-tracing settings: Step 6-7.
hint-render-preview = Rendered image: coming in Step 7.
hint-node-graph = Node-based compositor: coming in Step 8.
hint-log = The log is written to: { $path }
hint-log-none = No log file (folder not accessible): messages go to standard error.

reset-layout = Reset layout
viewport-hint = Orbit: middle click / Alt+click · Pan: Shift+middle click · Zoom: wheel · Select: click · Tools: W / E / R · Object/Face: 1 / 2 · Origin: Home

dock-close-tab = Close tab
dock-eject-tab = Move tab to a new window
dock-hide-tab-bar = Hide tab bar
dock-show-tab-bar = Show tab bar

## Outliner and editing
menu-add = Add
add-child-menu = Add child
prim-group = Group
prim-plane = Plane
prim-cube = Cube
prim-cylinder = Cylinder
prim-cone = Cone
prim-sphere = Sphere
prim-torus = Torus
mode-object = Object
mode-face = Face
tool-move = Move
tool-rotate = Rotate
tool-scale = Scale
viewport-face-info = { $name } · face { $face }
op-extrude = Extrude
op-inset = Inset
op-bevel = Bevel
op-extrude-hint = Pushes the face along its normal (negative: inwards)
op-inset-hint = Shrinks the face inside its border and adds a ring of faces
op-bevel-hint = Chamfers the edges of the face (width measured inside the neighbouring faces)
delete = Delete
rename = Rename
move-to-root = Move to top level
empty-scene = Empty scene: add an object with the "Add" menu.
undo = Undo
redo = Redo

cmd-scene-add-node = Add node
cmd-scene-remove-node = Remove node
cmd-scene-rename-node = Rename node
cmd-scene-set-transform = Change transform
cmd-scene-reparent-node = Move in hierarchy
cmd-other = Scene change

history-hint = { $action }: { $edit } ({ $shortcut })
history-nothing = { $action }: nothing to do
edit-failed = Edit failed: { $error }

## Files
menu-file = File
file-new = New
file-open = Open…
file-save = Save
file-save-as = Save as…
open-title = Open a project
save-as-title = Save project as
path-label = File path:
projects-found = Projects in the folder:
button-open = Open
button-save = Save
button-replace = Replace
button-cancel = Cancel
button-discard = Discard changes
file-exists = This file already exists: it will be replaced.
unsaved-title = Unsaved changes
unsaved-body = The project has unsaved changes. Discard them?
untitled = Untitled
window-title = { $name }{ $mark } — Space3D
open-failed = Could not open: { $error }
save-failed = Could not save: { $error }
default-file-stem = untitled
file-import = Import model…
file-export = Export model…
import-title = Import a model
export-title = Export the model
button-import = Import
button-export = Export
model-formats = Formats: .glb, .gltf, .obj (chosen by the file extension)
import-failed = Could not import: { $error }
export-failed = Could not export: { $error }
import-done = Imported { $file }: { $meshes } objects, { $faces } faces.
import-note-split =  { $count } non-manifold object(s): faces kept separate.
import-note-dropped =  { $count } degenerate face(s) skipped.
export-done = Exported { $file }: { $meshes } meshes, { $faces } faces.
cmd-scene-import = Import

## Settings and recovery
settings-button = Settings
settings-title = Settings
settings-language = Language
language-auto = System language
settings-autosave = Autosave
settings-autosave-minutes = Interval (minutes)
button-close = Close
recovery-title = Project to recover
recovery-body = Space3D stopped with unsaved changes. Recover them?
recovery-restore = Recover
recovery-ignore = Ignore

hint-properties = Select an object to see its properties.
props-not-a-mesh = Not a mesh: no modifiers.
props-modifiers = Modifiers
props-add-modifier = + Add modifier
props-no-modifiers = No modifier: the mesh is shown as it is.
props-modifiers-hint = Non-destructive: the base mesh stays editable and the result is recomputed.
modifier-mirror = Mirror
modifier-array = Array
modifier-mirror-hint = Adds the reflection of the mesh through a plane through the object's origin
modifier-array-hint = Repeats the mesh along an offset
modifier-enabled = Enabled
modifier-axis = Axis
modifier-merge = Weld to plane
modifier-merge-hint = Welds the vertices near the plane and removes the faces lying in it
modifier-merge-distance = Distance
modifier-count = Count
modifier-relative = Relative
modifier-relative-hint = Offset as a multiple of the mesh size (1 = copies touch)
modifier-constant = Constant
modifier-constant-hint = Offset in object units, added to the relative offset
modifier-move-up = Move up in the stack
modifier-move-down = Move down in the stack
modifier-remove = Remove modifier
modifier-skipped = Skipped: it does not apply to this mesh.
cmd-scene-edit-modifiers = Edit modifiers
cmd-scene-edit-mesh = Edit mesh
props-boolean = Boolean
props-boolean-hint = Combines this object with another one. The second object is deleted and this object's modifiers are applied.
props-boolean-with = With
props-boolean-choose = Choose an object…
props-boolean-apply = Apply
props-boolean-no-tool = No other mesh in the scene.
boolean-union = Union
boolean-difference = Difference
boolean-intersection = Intersection
boolean-union-hint = Merges both objects into one volume
boolean-difference-hint = Carves the shape of the second object out of this one
boolean-intersection-hint = Keeps only the volume the two objects share
cmd-scene-boolean = Boolean

# Materials (P2.7)
mat-title = Material
mat-new = + New
mat-new-hint = Creates a material and assigns it to the object (or to the selected face)
mat-object = Object
mat-face = Face { $face }
mat-none = (None)
mat-inherit = (Same as object)
mat-empty = No material: pick one from the list or create one.
mat-name = Name
mat-color = Colour
mat-metallic = Metallic
mat-roughness = Roughness
mat-emission = Emission
mat-strength = Strength
mat-checker = UV checker
mat-checker-hint = Shows a checkerboard on the triplanar (box-projected) UVs, in object units, to check the mapping
mat-uv-scale = UV scale
mat-delete = Delete
mat-delete-hint = Removes the material from the library: everything using it goes back to the default look
mat-uses = Uses: { $count }
mat-default-name = Material { $number }
cmd-scene-add-material = Add material
cmd-scene-set-material = Edit material
cmd-scene-assign-material = Assign material
cmd-scene-remove-material = Delete material

# Generators (P3.1)
menu-generators = Generators
gen-title = Generator
gen-hint = Changing a parameter rebuilds the object; editing the mesh by hand detaches it from its generator.
gen-seed = Seed
gen-seed-hint = Same seed + same parameters = same object, on every machine
gen-reroll = Re-roll
gen-reroll-hint = New seed and new values for every unlocked parameter
gen-lock-hint = Locked: "Re-roll" leaves this value alone
gen-unknown = Unknown generator: { $id }
cmd-scene-generate = Edit a generator
gen-pylon = Pylon
gen-pylon-tiers = Tiers
gen-pylon-base-width = Base width
gen-pylon-tier-height = Tier height
gen-pylon-taper = Taper
gen-pylon-twist = Twist (°)
gen-pylon-shape = Shape
gen-pylon-shape-box = Box
gen-pylon-shape-round = Round
gen-pylon-shape-mixed = Mixed
gen-pylon-fins = Fins
gen-ship = Ship
gen-ship-hull = Hull
gen-ship-hull-dart = Dart
gen-ship-hull-wedge = Wedge
gen-ship-hull-brick = Brick
gen-ship-hull-hammer = Hammer
gen-ship-hull-cigar = Cigar
gen-ship-length = Length
gen-ship-beam = Beam (ratio)
gen-ship-depth = Depth (ratio)
gen-ship-sections = Sections
gen-ship-chamfer = Chamfer
gen-ship-bluntness = Nose bluntness
gen-ship-irregularity = Irregularity
gen-ship-wings = Wings
gen-ship-wings-none = None
gen-ship-wings-straight = Straight
gen-ship-wings-swept = Swept
gen-ship-wings-delta = Delta
gen-ship-wing-span = Wing span
gen-ship-engines = Engines
gen-ship-engine-size = Engine size
gen-ship-bridge = Bridge

# Greebles / kitbash (P3.2)
greeble-title = Greebles
greeble-hint = Scatters parts (boxes, pipes, vents, antennas) over the surface. Same seed + same settings = same result; the seed advances after each use.
greeble-face = Selected face
greeble-face-hint = Only on the face selected in the viewport (Face mode)
greeble-whole = Whole object
greeble-whole-hint = On every face of the object
greeble-style = Style
greeble-density = Density
greeble-density-hint = Average number of parts per unit of area
greeble-min-size = Min size
greeble-max-size = Max size
greeble-size-hint = Width of a part, in the object's local units
greeble-seed = Seed
greeble-apply = Scatter
greeble-style-mixed = Mixed
greeble-style-blocks = Blocks
greeble-style-pipes = Pipes
greeble-style-vents = Vents
greeble-style-antennas = Antennas
