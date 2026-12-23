# TODO

## Rendering

- **Fade shadows out instead of dropping them.** A wish of our own: the game drops them in one
  frame just as we do, so this is not a gap. A thing shadow disappears in one frame when
  its light leaves the caster's strongest-lights set, when the caster crosses into a sector
  whose light list lacks that light, or when the caster moves past the full-shadow camera
  distance and switches to the blob shadow. Fade the outgoing shadow (and fade the incoming one
  in) over a short time, and let a shadow that swings to the other side of the caster turn
  smoothly rather than jump.
