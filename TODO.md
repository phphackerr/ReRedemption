# TODO

## Rendering

- **Fade shadows out instead of dropping them.** A wish of our own: the game drops them in one
  frame just as we do, so this is not a gap. A thing shadow disappears in one frame when
  its light leaves the caster's strongest-lights set, when the caster crosses into a sector
  whose light list lacks that light, or when the caster moves past the full-shadow camera
  distance and switches to the blob shadow. Fade the outgoing shadow (and fade the incoming one
  in) over a short time, and let a shadow that swings to the other side of the caster turn
  smoothly rather than jump.
- **Offer several ways to smooth edges.** Now there is only a switch, "Smooth edges": MSAA 4x or
  nothing. Make it a choice in both launchers:
  - FXAA first, meant for phones, where MSAA takes about half of the graphics card's time. One
    pass over the finished scene, before the interface is drawn, so that text stays sharp.
    Measure what it costs on a phone.
  - SMAA and SSAA (the scene drawn larger than the screen) for computers.
  - Alpha to coverage along with MSAA, for the edges of cut-out textures such as grilles, leaves
    and hair.
  - Not TAA, nor DLSS or FSR 2 and later: they need motion vectors, which we do not have.
