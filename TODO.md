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

## Walking

- **Refuse a destination taken by another thing.** Test the walker's collide shape at the
  clicked spot; if another thing overlaps it, the order is refused.
- **Blocked walks.** Stop when closer than the collide radius; blocked by an actor: pause 300 ms
  and retry; on a detour: resume toward the goal after 100 ms; otherwise try a detour, failing
  that pause 500 ms and retry. We stop when blocked and not moving.

## Status bar heads

- **Feed and bite motions** on the bar head (needs feeding).
- **Blend between head motions** over 5 frames when an overlay ends or is stopped.
- **Lip sync on the bar head** while its member speaks.
