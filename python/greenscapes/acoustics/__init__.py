"""Acoustic-exposure surrogate model.

Two stages, as described in the paper and its supplementary material:

1. **Per-asset descriptors** (:mod:`greenscapes.acoustics.descriptors`):
   20,000 single-bounce Monte Carlo rays per incident direction are traced
   against each vegetation asset's geometry over a cosine-weighted hemisphere
   of incident directions. The outgoing-direction distribution yields the
   random-scattering fraction ``s_rand`` (ISO-17497-1-inspired), the
   normalized angular-spread descriptor ``d_n`` (ISO-17497-2-inspired), the
   energy-weighted mean outgoing direction ``mu``, and a heuristic intrinsic
   absorption ``alpha``. Results are stored per species in the species
   attribute database (``data/species/species.json``).

2. **Scene simulation** (:mod:`greenscapes.acoustics.simulate`): sound-energy
   density is evolved on the voxelized candidate scene with an anisotropic
   diffusion-with-decay model (explicit forward Euler under a CFL bound;
   open Dirichlet top/side boundaries; perfectly absorbing ground). A matched
   free-field reference isolates the vegetation effect; the objective is the
   excess attenuation ``dB = -10 log10(E_with / E_free)`` averaged over
   receivers placed along the walkable path network.

The solver uses CUDA via CuPy when available and falls back to a NumPy
implementation otherwise (slower, identical math).
"""
