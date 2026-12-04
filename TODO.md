# TODO

## Rendering

- **Fade shadows out instead of dropping them.** A thing shadow disappears in one frame when
  its light leaves the caster's strongest-lights set, when the caster crosses into a sector
  whose light list lacks that light, or when the caster moves past the full-shadow camera
  distance and switches to the blob shadow. Fade the outgoing shadow (and fade the incoming one
  in) over a short time, and let a shadow that swings to the other side of the caster turn
  smoothly rather than jump.

## Particles

- **Particle density setting.** The game scales each emitter's birth interval (divided by the
  density, at least 0.1) and its slot count (times the density) by a particle density setting.
  We always run at density 1.
- **Ball emit shape (emitshape 4).** Its points are not moved to the emitter or turned with it,
  so they land around the world origin. We keep that; only `flameSphere` uses it and it seems
  unused. Revisit if a used emitter turns up with it.
- **Weapon trails only while attacking.** A trail emitter on a weapon emits only while its
  wielder attacks (or when its flag 1 is set). We build weapon effect emitters only for static
  attack animations and have no such gate.
- **Liquid emitters without an owner.** The game makes liquid births only for an emitter on a
  thing, from that thing's position, and walks the groups with one turn counter shared by every
  liquid emitter. We use the emitter's own position and a counter per emitter.
- **Stopped emitters going away.** A stopped emitter whose last particle is gone (or a rain
  that has thinned out) is removed in the game; ours stay, empty.

## Walking

- **Blocked walks.** The player glances off, waits for and steps aside around things in the way,
  but does not check that the spot beside the way still leads on to the goal (a way through the
  sectors within 5000 units), and other walkers (NPCs) still just stop. A wall in the way of a
  step aside ends the walk.
- **Walker shape against spheres.** A walker's cylinder is tested against a sphere as a padded
  segment; the exact test is unchecked.

## Using things

- **View beside one pane.** With a pane open on one side only, the game draws the world in the
  other half of the screen (above the status bar) with half the field of view; we draw it full
  size behind the pane.
- **Vault screen leftovers.** A click on the inventory pane's art outside its grids still puts a
  held item down in the world (the vault pane already holds it).
- **Props and containers without scripts.** A click on any highlighted prop walks up to it, and
  an unopened container is broken open on reaching it (loot spawned, opening motion). We only
  walk up to things with a clicked script; other clicks walk to the floor spot.
- **Use pace.** Walking up to use something runs past 300 away and walks closer, whatever Shift
  says.

## Status bar messages

- **Message box scroll bar.** The box's scroll bar (`sbScrollBar` with its slider) follows the
  newest message and lets the player scroll back; we draw neither and cannot scroll back.
- **Other messages.** Only script prints reach the box; other game messages sent to it are not
  routed there yet.
- **Large description delay.** Some hovers show the large description box only 1.5 s after the
  small one (others at once); we always show it at once, fading in with the small box.
- **Blending of the rest of the UI on an sRGB screen.** Text now mixes its stored values, but
  plain shapes (their colour and translucency) and the soft edges of UI art still mix decoded
  values, so a half-transparent piece comes out lighter than in the game.
- **Art pieces wider than their image.** A piece shows its image one texel per unit; the one
  piece wider than its image (the multiplayer escape menu's right part) is stretched instead,
  since whether the image repeats there is unchecked.

## Status bar heads

- **Feed and bite motions** on the bar head (needs feeding).
- **Blend between head motions** over 5 frames when an overlay ends or is stopped.
- **Lip sync on the bar head** while its member speaks.
