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
hint-render-settings = Path-traced render settings.
hint-render-preview = No render yet: start it from the settings.
hint-node-graph = Compositing graph: right-click to add, drag an output port to an input to link.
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
mat-specular = Specular
mat-specular-hint = Reflectance of non-metals seen head-on (0.5 = 4 %, plastic, paint)
mat-clearcoat = Clear coat
mat-clearcoat-hint = A glossy transparent layer over the surface (lacquer, car paint)
mat-coat-roughness = Coat roughness
mat-presets = Presets
mat-presets-hint = Creates a material from a preset and assigns it to the object (or to the selected face)
mat-cat-metal = Metals
mat-cat-paint = Paints
mat-cat-polymer = Plastics and ceramics
mat-cat-emissive = Lights
mat-preset-chrome = Chrome
mat-preset-polished-aluminium = Polished aluminium
mat-preset-brushed-aluminium = Brushed aluminium
mat-preset-steel = Steel
mat-preset-gunmetal = Gunmetal
mat-preset-titanium = Titanium
mat-preset-gold = Gold
mat-preset-copper = Copper
mat-preset-brass = Brass
mat-preset-hull-white = White hull
mat-preset-hull-grey = Grey hull
mat-preset-safety-orange = Safety orange
mat-preset-matte-black = Matte black
mat-preset-lacquer-red = Red lacquer
mat-preset-lacquer-blue = Blue lacquer
mat-preset-lacquer-black = Black lacquer
mat-preset-white-plastic = White plastic
mat-preset-rubber = Rubber
mat-preset-white-ceramic = White ceramic
mat-preset-neon-cyan = Cyan neon
mat-preset-window-orange = Orange window
mat-preset-warm-white = Warm white
mat-preset-alert-red = Alert red
mat-preset-screen-green = Green screen
mat-cat-hull = Procedural hulls
mat-hull = Procedural hull
mat-hull-hint = Plates, panel lines, wear and dirt computed on the surface, no texture needed
mat-hull-plates = Panel lines
mat-hull-plates-hint = Grooves between the plates (0 = none)
mat-hull-plate-size = Plate size
mat-hull-plate-size-hint = Edge of one plate, in local units of the object
mat-hull-line-width = Line width
mat-hull-variation = Variation
mat-hull-variation-hint = Each plate gets a slightly different tone and gloss
mat-hull-wear = Wear
mat-hull-wear-hint = Paint chipped down to bare metal, mostly along plate edges
mat-hull-dirt = Dirt
mat-hull-dirt-hint = Grime and streaks gathering in the panel lines
mat-hull-seed = Seed
mat-preset-hull-clean-white = Clean white hull
mat-preset-hull-military-grey = Military grey hull
mat-preset-hull-stealth-black = Stealth black hull
mat-preset-hull-worn-freighter = Worn freighter
mat-preset-hull-battle-damaged = Battle-damaged hull
mat-preset-hull-orange-industrial = Orange industrial hull
mat-cat-windows = Windows and light strips
mat-emap = Emission map
mat-emap-hint = Restricts the glow to windows or strips, computed on the surface, no texture
mat-emap-pattern = Pattern
mat-emap-pattern-solid = Uniform
mat-emap-pattern-bands = Bands
mat-emap-pattern-windows = Windows
mat-emap-cell-size = Cell size
mat-emap-cell-size-hint = Height of a window row or period of the bands, in local units of the object
mat-emap-aspect = Width / height ratio
mat-emap-aspect-hint = Width of a window cell divided by its height
mat-emap-fill = Fill
mat-emap-fill-hint = Size of the window (or band) as a fraction of its cell
mat-emap-lit = Lit
mat-emap-lit-hint = Share of the windows (or band rows) that are switched on
mat-emap-variation = Variation
mat-emap-variation-hint = Each lit window has a slightly different brightness
mat-preset-windows-orange = Orange windows
mat-preset-windows-warm-dense = Warm white windows, dense
mat-preset-windows-cool-sparse = Cool blue windows, sparse
mat-preset-strip-orange = Orange light strip
mat-preset-strip-cyan = Cyan light strip
cmd-scene-add-material = Add material
cmd-scene-set-material = Edit material
cmd-scene-assign-material = Assign material
cmd-scene-remove-material = Delete material

# Generators (P3.1)
menu-generators = Generators
gen-title = Generator
gen-hint = Changing a parameter rebuilds the object; editing the mesh by hand detaches it from its generator.
gen-style = Style
gen-style-hint = Sets every unlocked parameter to a style; the seed stays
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
gen-ship-panels = Panels
gen-ship-windows = Windows
gen-ship-antennas = Antennas
gen-ship-lights = Navigation lights
gen-building = Building
gen-building-kind = Type
gen-building-kind-tower = Tower
gen-building-kind-arch = Arch
gen-building-kind-bridge = Bridge
gen-building-kind-blocks = Modular blocks
gen-building-width = Width
gen-building-height = Height
gen-building-modules = Modules
gen-building-taper = Taper
gen-building-irregularity = Irregularity
gen-building-bands = Bands and walkways
gen-building-windows = Windows
gen-building-beacons = Beacons
gen-city = City
gen-city-blocks = Blocks per side
gen-city-lots = Lots per block side
gen-city-variants = Building models
gen-city-lot-size = Lot size
gen-city-street-width = Street width
gen-city-min-height = Lowest buildings
gen-city-max-height = Tallest buildings
gen-city-vacancy = Empty lots
gen-asteroids = Asteroid field
gen-asteroids-shape = Shape
gen-asteroids-shape-belt = Belt
gen-asteroids-shape-cloud = Cloud
gen-asteroids-count = Number of rocks
gen-asteroids-radius = Radius
gen-asteroids-inner = Inner radius (belt)
gen-asteroids-thickness = Thickness / flattening
gen-asteroids-min-size = Smallest rocks
gen-asteroids-max-size = Biggest rocks
gen-asteroids-clumping = Clumping
gen-asteroids-elongation = Elongation
gen-asteroids-roughness = Roughness
gen-asteroids-variants = Rock models
gen-robot = Robot
gen-robot-kind = Type
gen-robot-kind-humanoid = Humanoid
gen-robot-kind-mech = Mech
gen-robot-kind-drone = Drone
gen-robot-height = Height
gen-robot-bulk = Bulk
gen-robot-head = Head
gen-robot-head-dome = Dome
gen-robot-head-box = Box
gen-robot-head-visor = Visor
gen-robot-head-cyclops = Cyclops
gen-robot-hands = Hands
gen-robot-hands-fists = Fists
gen-robot-hands-claws = Claws
gen-robot-hands-cannons = Cannons
gen-robot-limbs = Legs / rotor arms
gen-robot-armor = Armor
gen-robot-details = Details
gen-robot-asymmetry = Asymmetry
gen-robot-lights = Lights
gen-preset-ship-military = Military
gen-preset-ship-cargo = Cargo
gen-preset-ship-sleek = Sleek / retro
gen-preset-ship-alien = Alien
surface-hull = Hull
surface-trim = Panels and trim
surface-window = Lit windows
surface-port = Port light
surface-starboard = Starboard light
surface-glow = Engine glow
surface-beacon = Beacon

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

# World: starfield and nebula (P4.1)
cmd-scene-set-world = Edit the world
world-title = World
world-hint = The sky around the scene: stars and a nebula. It also lights the objects.
world-seed = Seed
world-seed-hint = Same seed + same settings = same sky, on every machine
world-reroll = Re-roll
world-reroll-hint = New seed and new palette; the other settings stay
world-reset = Default
world-reset-hint = Restores every world setting
world-star-density = Star density
world-star-brightness = Star brightness
world-nebula-amount = Nebula
world-nebula-scale = Cloud size
world-nebula-glow = Core glow
world-palette = Palette
world-palette-hint = The three colours the nebula blends between
world-light = Sky light
world-light-hint = How strongly the sky lights the objects (1 = as it looks, 0 = none)

# Planets (P4.2)
cmd-scene-set-planet = Edit the planet
menu-planets = Planets
planet-kind-terrestrial = Terrestrial planet
planet-kind-gas = Gas giant
planet-kind-ice = Ice planet
planet-title = Planet
planet-hint = A procedural planet. Its radius is the object's scale: resize it with the gizmo.
planet-kind = Type
planet-kind-hint = Changing the type restores the usual colours of that type
planet-seed = Seed
planet-seed-hint = Same seed + same settings = same planet, on every machine
planet-reroll = Re-roll
planet-reroll-hint = New seed and new colours; the other settings stay
planet-scale = Detail size
planet-scale-hint = Size of continents, bands or plates (higher = smaller)
planet-relief-terrestrial = Relief
planet-relief-gas = Turbulence
planet-relief-ice = Relief
planet-coverage-terrestrial = Oceans
planet-coverage-gas = Storms
planet-coverage-ice = Cracks
planet-caps = Polar caps
planet-caps-hint = Size of the ice caps at the poles
planet-palette = Colours
planet-palette-terrestrial = Ocean, lowland, highland
planet-palette-gas = Light band, dark band, storm
planet-palette-ice = Ice, cracks, frost
planet-atmosphere = Atmosphere
planet-atmosphere-hint = Thickness of the halo around the planet (0 = none)
planet-atmosphere-colour = Atmosphere colour
planet-clouds = Clouds
planet-clouds-hint = Share of the planet covered by clouds (0 = clear sky)
planet-city-lights = City lights
planet-city-lights-hint = Brightness of the cities on the night side, on dry land
planet-kind-moon = Moon
planet-relief-moon = Crater depth
planet-coverage-moon = Dark plains
planet-palette-moon = Highland, plains, crater rims
planet-ring = Rings
planet-ring-hint = Opacity of the rings (0 = none). They follow the equator: tilt the planet to tilt them.
planet-ring-inner = Inner edge
planet-ring-outer = Outer edge
planet-ring-radius-hint = Distance from the centre, in planet radii
planet-ring-colour = Ring colour
cmd-scene-set-star = Edit the star
menu-stars = Stars
star-kind-sun = Sun
star-kind-red-dwarf = Red dwarf
star-kind-blue-giant = Blue giant
star-title = Star
star-hint = A procedural star. Its radius is the object's scale: resize it with the gizmo.
star-seed = Seed
star-seed-hint = Same seed + same settings = same star and same flare, on every machine
star-reroll = Re-roll
star-reroll-hint = New seed (other granules, other ghosts); the settings stay
star-temperature = Temperature
star-temperature-hint = Surface temperature: red-orange below 3,500 K, white near 6,000 K, blue above 10,000 K
star-intensity = Intensity
star-intensity-hint = Brightness of the star and of its flare
star-granulation = Granulation
star-granulation-hint = Contrast of the boiling surface (granules and cool spots)
star-corona = Corona
star-corona-hint = Size and strength of the soft glow around the star
star-flare-title = Lens flare
star-flare = Flare strength
star-flare-hint = Overall strength of the lens flare (0 = none). It fades when the star is hidden.
star-ghosts = Ghosts
star-ghosts-hint = Reflections strung along the line from the middle of the screen to the star
star-streaks = Spikes
star-streaks-hint = Number of diffraction spike lines (2 = a cross)
star-streak-length = Spike length
star-halo = Ring
star-halo-hint = Strength of the glowing ring around the star
star-dispersion = Colour fringes
star-dispersion-hint = Colour separation on the ring and the ghosts

# Lights and camera lens (P5.4)
cmd-scene-set-light = Edit light
cmd-scene-set-volume = Edit volume
cmd-scene-set-lens = Edit lens
menu-lights = Lights
light-kind-sun = Sun
light-kind-point = Point light
light-kind-area = Area light
light-title = Light
light-hint = Place and aim it with the gizmo: it shines along its −Z axis. It adds to the sky's light; the first 8 lights of the scene light the view (no cast shadows yet).
light-kind = Type
light-color = Colour
light-intensity = Intensity
light-intensity-hint = Sun: strength of the light received. Point and area: strength at 1 unit of distance, falling off with the square of the distance.
light-size-sun = Apparent diameter
light-size-sun-hint = In degrees. The bigger, the wider and softer the highlights (the real Sun: 0.5°).
light-size-point = Radius
light-size-point-hint = Radius of the glowing ball, in scene units: the bigger, the wider the highlights.
light-width = Width
light-height = Height
light-area-hint = A glowing rectangle that shines on one side only: the side it faces.
lens-title = Camera
lens-hint = The view's lens: focal length, aperture, focus. One scene unit is one metre.
lens-focal = Focal length
lens-focal-hint = In millimetres (36 x 24 mm sensor). The longer, the narrower the view.
lens-fov = Vertical field of view: { $degrees }°
lens-dof = Depth of field
lens-dof-hint = Blurs what is outside the zone of sharpness. Most visible with a long lens and a wide aperture.
lens-fstop = Aperture
lens-fstop-hint = F-number f/N: the smaller, the stronger the blur.
lens-auto-focus = Focus on the target
lens-auto-focus-hint = Focuses on the point the camera orbits around.
lens-focus = Focus distance
lens-focus-hint = In scene units (metres), when focusing on the target is off.
lens-reset = Reset lens

# Fog (P5.5)
cmd-scene-set-fog = Edit fog
fog-title = Fog
fog-hint = A haze that thickens near the ground and thins out higher up. One scene unit is one metre.
fog-enabled = Fog
fog-enabled-hint = Veils distant objects, faster near the ground. Off, the picture is exactly the one without fog.
fog-color = Colour
fog-visibility = Visibility
fog-visibility-hint = Distance, in scene units, at which 98% of the light is lost looking horizontally at ground level.
fog-height = Height
fog-height-hint = Thickness of the layer: the haze is 2.7 times thinner every time you climb by this height. A very large value gives a uniform fog.
fog-base = Ground altitude
fog-base-hint = Altitude where the haze is densest.
fog-glow = Glow
fog-glow-hint = The haze lights up towards the world's key light (0 = plain haze).
fog-sky = Sky veil
fog-sky-hint = Share of the haze that also covers the sky and its stars (0 = clear sky behind the haze).
fog-rays = Light shafts
fog-rays-hint = Share of the glow that the shadows of the main light cut: gaps in the shadows draw shafts in the haze (0 = none). Needs shadows (Properties → Shadows) and some glow.
fog-noise = Haze clouds
fog-noise-hint = Depth of the noise that modulates the density: 0 = uniform haze, 1 = clouds with clear gaps. Shown in the viewport (ray marching, with a little grain) and in the path-traced render.
fog-noise-scale = Cloud size
fog-noise-scale-hint = Size of a noise cell, in scene units: the largest clouds are a few cells across.
fog-noise-octaves = Detail
fog-noise-octaves-hint = Layers of noise, each twice as fine (1 to 5).
fog-noise-seed = Cloud seed
fog-noise-seed-hint = Another number, another cloud pattern.
fog-reset = Reset fog

# Shadows (P6.1)
cmd-scene-set-shadows = Edit shadows
shadow-title = Shadows
shadow-hint = Shadows cast by objects under the world's key light, in cascades: sharp near the camera, wider farther away.
shadow-enabled = Shadows
shadow-enabled-hint = Off, the picture is exactly the one without shadows. Planets and stars cast no shadow.
shadow-resolution = Resolution
shadow-resolution-hint = Side of a shadow map, in texels. Larger = sharper shadows, more memory.
shadow-cascades = Cascades
shadow-cascades-hint = Number of slices of the view that each get their own map (1 to 4). More cascades = sharper nearby shadows.
shadow-distance = Range
shadow-distance-hint = How far shadows are drawn, in scene units. 0 = automatic: it follows the zoom.
shadow-strength = Strength
shadow-strength-hint = 1 = the key light is fully blocked in shadow; less = lighter shadows.
shadow-softness = Softness
shadow-softness-hint = Width of the shadow's edge (0 = hard).
shadow-bias = Bias
shadow-bias-hint = Fixes stray shadows on surfaces (in texels). Too large detaches the shadow from its object.
shadow-reset = Reset shadows

# Ambient occlusion (P6.2)
cmd-scene-set-ao = Edit ambient occlusion
cmd-scene-set-post = Edit post-processing
cmd-scene-set-compositing = Edit compositing graph
ao-title = Ambient occlusion
ao-hint = Darkens creases and contacts where surfaces meet, as if the sky were hidden there. Computed from the depth of the view.
ao-enabled = Ambient occlusion
ao-enabled-hint = Off, the picture is exactly the one without it. Sky and light sources are not darkened.
ao-radius = Radius
ao-radius-hint = How far from a surface something still darkens it, in scene units. 0 = automatic: it follows the zoom.
ao-intensity = Intensity
ao-intensity-hint = Darkness of the effect (1 = natural, 0 = none).
ao-quality = Quality
ao-quality-hint = Samples per pixel (1 to 3). More = smoother, slower.
ao-reset = Reset ambient occlusion

# Post-processing (P6.3)
post-title = Post-processing
post-hint = Bloom makes bright areas glow; temporal anti-aliasing smooths edges and the grain of the other effects by blending successive images.
post-bloom = Bloom
post-bloom-hint = Bright areas glow. Off, nothing is drawn for it. The view is not HDR: only what reaches the threshold on screen glows.
post-threshold = Threshold
post-threshold-hint = Brightness from which a pixel starts to glow (0 = everything, 1 = only pure white).
post-intensity = Intensity
post-intensity-hint = Strength of the glow (0 = none).
post-radius = Radius
post-radius-hint = How far the glow spreads: a tight halo at 0, a veil over a large part of the view at 1.
post-taa = Temporal anti-aliasing
post-taa-hint = Smooths edges and steadies the grain of ambient occlusion and light shafts. Off, the picture is exactly the one without it. Objects that move may leave a short trail.
post-feedback = History
post-feedback-hint = Share of the previous images kept. More = steadier, but a longer trail behind moving things.
post-reset = Reset post-processing

image-export-menu = Export image…
image-export-title = Export the image
image-export-size = Resolution:
image-export-hint = The image is drawn in tiles and written as a PNG as it goes: the memory used is that of one tile, not of the image. Every pixel is the average of 8 samples (anti-aliasing); shadows, occlusion, fog and bloom are those of the view.
image-export-button = Export image
image-size-hd = Full HD
image-size-4k = 4K UHD
image-size-8k = 8K UHD
image-size-square = Square 4K
image-export-progress = Exporting the image: { $percent }%
image-export-done = Image { $file } exported ({ $width } × { $height }).
image-export-failed = Could not export the image: { $error }
image-export-cancelled = Image export cancelled.
image-export-passes = Images to export:
image-pass-beauty = Final image
image-pass-beauty-hint = The image as seen: 8-bit PNG, anti-aliased.
image-pass-depth = Depth
image-pass-depth-hint = Distance of the surface along the camera axis: 16-bit grey PNG, logarithmic from 0.001 to 10¹² units (white = nothing).
image-pass-normal = Normals
image-pass-normal-hint = World-space normal, n × 0.5 + 0.5 in RGB; transparent where nothing is drawn. Not anti-aliased.
image-pass-emission = Emission
image-pass-emission-hint = Only the light the surfaces emit (lit windows, light strips, stars, city lights), in sRGB.
image-pass-id = Object IDs
image-pass-id-hint = Node number + 1 over 24 bits (red = lowest byte); transparent where nothing is drawn. Not anti-aliased: to make masks.
image-pass-ao = Ambient occlusion
image-pass-ao-hint = The occlusion alone, sRGB grey (white = unoccluded), even when it is off in the view. Passes are written next to the image: name.depth.png, name.normal.png…

# Volumes of haze (P7.3)
menu-volumes = Volumes
volume-shape-sphere = Sphere of haze
volume-shape-box = Box of haze
volume-title = Volume of haze
volume-hint = A pocket of haze, smoke or cloud. Place, scale and rotate it with the gizmo: a stretched sphere is an ellipsoid, a stretched box any block. Drawn by the path tracer only; the viewport shows its outline.
volume-shape = Shape
volume-color = Colour
volume-color-hint = Share of the light the medium scatters, per channel: white scatters everything (cloud), dark mostly absorbs (smoke).
volume-density = Density
volume-density-hint = Opacity per scene unit: 0.05 is a faint haze, 1 a dense cloud over one unit.
volume-glow = Glow
volume-glow-hint = The medium throws its light forward, towards the viewer when looking against the light (0 = evenly in every direction).
volume-edge = Soft edge
volume-edge-hint = Share of the radius over which the density fades out towards the surface: 0 = sharp edge, 1 = fades from the centre.
volume-noise = Noise
volume-noise-hint = Depth of the noise that modulates the density inside the volume: 0 = uniform medium, 1 = patches and gaps. The pattern follows the volume when it moves, turns or scales.
volume-noise-scale = Patch size
volume-noise-scale-hint = Size of a noise cell, in scene units: the largest patches are a few cells across.
volume-noise-octaves = Detail
volume-noise-octaves-hint = Layers of noise, each twice as fine (1 to 5).
volume-noise-seed = Noise seed
volume-noise-seed-hint = Another number, another pattern.

render-size = Image size
render-samples = Samples per pixel
render-samples-hint = The more there are, the less noisy the image, and the longer it takes.
render-denoise = Denoising
render-denoise-hint = Auto: Intel OIDN when installed, else the built-in filter. Denoising follows the render: the image sharpens while it is computed.
render-denoise-off = Off
render-denoise-auto = Auto (OIDN, else built-in filter)
render-denoise-oidn = Intel OIDN
render-denoise-atrous = Built-in filter (à-trous)
render-atrous-samples = Built-in filter up to
render-atrous-samples-hint = The built-in filter helps the first samples but smears detail afterwards: past this many samples per pixel the raw image is shown. Does not apply to OIDN.
render-start = Start render
render-cancel = Cancel render
render-empty = No render yet: start it from the settings panel.
render-idle = Ready.
render-progress = { $done } / { $total } samples ({ $percent }%)
render-shown-denoised = Denoised image: { $backend } ({ $device })
render-shown-raw = Raw image (not denoised)
render-atrous-name = built-in filter
render-failed = The render failed: { $error }
render-view = Show
render-view-hint = The image, or one of the tracer's data passes (same conventions as the viewport's passes): depth, normal, emission, node identifier, traced ambient occlusion. Passes show the scene and camera of the last render started.
render-view-image = Image
render-view-depth = Depth
render-view-normal = Normal
render-view-emission = Emission
render-view-id = ID
render-view-ao = Occlusion
render-device = Trace on
render-device-hint = Auto: the graphics card when it can run the path tracer, else the processor. The processor is slower and does not draw planets, stars, fog, volumes, the nebula or the surface layers (clear coat, hull, checker, emission patterns).
render-device-auto = Auto
render-device-gpu = Graphics card
render-device-cpu = Processor
render-oidn-device = OIDN device
render-oidn-device-hint = Where Intel OIDN denoises. Auto: the first graphics card it can drive, else the processor (a card that fails hands over to the processor). Graphics card: only a card, else the built-in filter.
render-oidn-device-auto = Auto
render-oidn-device-cpu = Processor
render-oidn-device-gpu = Graphics card
render-save = Save image
render-save-hint = Saves the picture on show (the render, denoised as shown, or the pass on view) as a PNG. A relative name goes to the projects folder.
render-save-path = File name
render-preparing = Preparing the scene...
render-on-cpu = Traced by the processor.
render-limit-planets = Not drawn by the processor: planets and rings.
render-limit-stars = Not drawn by the processor: stars.
render-limit-fog = Not drawn by the processor: fog.
render-limit-volumes = Not drawn by the processor: volumes.
render-limit-nebula = Not drawn by the processor: the nebula (the sky stays a flat colour).
render-limit-layers = Simplified by the processor: clear coat, hull, checker and emission patterns.

# Compositor (P8.1)
panel-composite-preview = Compositing preview
hint-composite-preview = The composited picture, live.
composite-empty = Nothing to composite: start a render first (Render workspace).
composite-busy = Evaluating…
composite-reset = Reset graph
composite-reset-hint = Replaces the graph with the starting one (image → exposure → saturation → output).
composite-stops = Stops
composite-amount = Saturation
composite-mode = Mode
composite-factor = Strength
composite-source-name = Source
composite-source-image = Image
composite-source-depth = Depth
composite-source-normal = Normal
composite-source-emission = Emission
composite-source-id = ID
composite-source-ao = Occlusion
composite-add = + Add
composite-delete = Delete node
composite-cycle = Link refused: it would make the graph loop.
composite-node-source = Image
composite-node-exposure = Exposure
composite-node-saturation = Saturation
composite-node-mix = Mix
composite-node-output = Output
composite-blend-mix = Crossfade
composite-blend-add = Add
composite-blend-multiply = Multiply
composite-blend-screen = Screen
composite-threshold = Threshold
composite-intensity = Intensity
composite-size = Size
composite-angle = Angle (°)
composite-directions = Streaks
composite-tint = Tint
composite-node-glare = Glare
composite-glare-bloom = Halo (bloom)
composite-glare-streaks = Streaks
composite-node-curves = Curves
composite-node-split-tone = Split toning
composite-channel-master = RGB
composite-channel-red = R
composite-channel-green = G
composite-channel-blue = B
composite-curve-reset = Straight
composite-curve-hint = Click: add a point · drag: move · double-click or right-click: remove
composite-shadows = Shadows
composite-highlights = Highlights
composite-balance = Balance
composite-strength = Strength
composite-radius = Radius
composite-seed = Seed
composite-node-vignette = Vignette
composite-node-aberration = Chromatic aberration
composite-node-grain = Film grain
composite-node-sharpen = Sharpen
composite-effect-amount = Amount
