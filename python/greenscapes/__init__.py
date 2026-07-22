"""GreenScapes: optimized vegetation configurations in cities.

Python components of the GreenScapes pipeline:

- :mod:`greenscapes.pipeline`  - VLM layout generation, instance extraction,
  projection into world coordinates, feasibility repair, and viewpoint
  construction (paper Sec. "OSM Preprocessing", "Top-down Layout Generation").
- :mod:`greenscapes.acoustics` - the two-stage acoustic-exposure surrogate:
  per-asset ray-cast descriptors and the diffusion-with-decay solver
  (paper Sec. "In-scene Rendering and Metric Computation", supplementary
  Sec. "Acoustic-Exposure Details").
- :mod:`greenscapes.analysis`  - style metrics (orientation entropy,
  linearity), optimization-trace plotting, and figure tooling
  (paper Sec. "Results and Validation").

The 3D renderer and CMA-ES refinement loop live in the Rust crate under
``engine/``.
"""

__version__ = "1.0.0"
