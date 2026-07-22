"""Anisotropic diffusion-with-decay solver on a 3D voxel grid.

Explicit forward-Euler update of the sound-energy density

    dE/dt = div(D(x) grad E) - lambda(x) E,

with a 6-neighbor finite-difference stencil and face-averaged diffusion
coefficients. Domain borders and ground voxels are Dirichlet ``E = 0``
(open top/sides, perfectly absorbing ground; ISO 9613-2 porous-ground
setting G = 1).

The CUDA kernel (CuPy) reproduces the implementation used for the paper;
the NumPy path computes the identical update on the CPU.
"""

from __future__ import annotations

import numpy as np

try:
    import cupy as cp

    HAVE_CUPY = True
except Exception:  # pragma: no cover - environment-dependent
    cp = None
    HAVE_CUPY = False
# NB: HAVE_CUPY is downgraded again below (after _KERNEL_SOURCE) if CuPy
# imports but cannot actually compile kernels on this machine.

_KERNEL_SOURCE = r"""
struct Params {
    int dim_x;
    int dim_y;
    int dim_z;
    float dt;
    float dx_sq;
    unsigned char ground_id;
};

__device__ inline void handle_neighbor(
    int idx_neighbor,
    const unsigned char* grid,
    const float* U,
    const float* D_lut,
    float D_center,
    float current_u,
    float dx_sq,
    unsigned char ground_id,
    float* flux_sum
)
{
    int type_n = grid[idx_neighbor];

    if (type_n != ground_id) {
        float U_n = U[idx_neighbor];
        float Dn = D_lut[type_n];

        float D_avg = 0.5f * (D_center + Dn);
        *flux_sum += D_avg * (U_n - current_u) / dx_sq;
    }
}

extern "C" __global__
void diffusion_step(
    const float* U,
    const unsigned char* grid,
    const float* Dx_lut,
    const float* Dy_lut,
    const float* Dz_lut,
    const float* Decay_lut,
    const Params* p,
    float* U_new
)
{
    int i = blockDim.x * blockIdx.x + threadIdx.x;

    int total_size = p->dim_x * p->dim_y * p->dim_z;
    if (i >= total_size) return;

    int z = i % p->dim_z;
    int y = (i / p->dim_z) % p->dim_y;
    int x = i / (p->dim_z * p->dim_y);

    if (x <= 0 || x >= p->dim_x - 1 ||
        y <= 0 || y >= p->dim_y - 1 ||
        z <= 0 || z >= p->dim_z - 1) {
        U_new[i] = 0.0f;
        return;
    }

    int type_c = grid[i];

    if (type_c == p->ground_id) {
        U_new[i] = 0.0f;
        return;
    }

    float Dx = Dx_lut[type_c];
    float Dy = Dy_lut[type_c];
    float Dz = Dz_lut[type_c];
    float decay = Decay_lut[type_c];

    float current = U[i];
    float flux_sum = 0.0f;

    int off_x = p->dim_z * p->dim_y;
    int off_y = p->dim_z;
    int off_z = 1;

    handle_neighbor(i + off_x, grid, U, Dx_lut, Dx, current, p->dx_sq, p->ground_id, &flux_sum);
    handle_neighbor(i - off_x, grid, U, Dx_lut, Dx, current, p->dx_sq, p->ground_id, &flux_sum);

    handle_neighbor(i + off_y, grid, U, Dy_lut, Dy, current, p->dx_sq, p->ground_id, &flux_sum);
    handle_neighbor(i - off_y, grid, U, Dy_lut, Dy, current, p->dx_sq, p->ground_id, &flux_sum);

    handle_neighbor(i + off_z, grid, U, Dz_lut, Dz, current, p->dx_sq, p->ground_id, &flux_sum);
    handle_neighbor(i - off_z, grid, U, Dz_lut, Dz, current, p->dx_sq, p->ground_id, &flux_sum);

    float decay_scaled = decay * p->dt;
    decay_scaled = fminf(decay_scaled, 1.0f);

    float val_new = current * (1.0f - decay_scaled) + p->dt * flux_sum;
    if (val_new < 0.0f) val_new = 0.0f;

    U_new[i] = val_new;
}
"""

if HAVE_CUPY:
    # CuPy can import fine yet be unable to JIT kernels — typically a machine
    # with only the NVIDIA driver and no CUDA headers (fix: install
    # `cupy-cuda12x[ctk]`, or set CUDA_PATH to a CUDA Toolkit). Probe both
    # compilation paths the solver relies on (the raw diffusion kernel and an
    # elementwise/reduction op) and fall back to the NumPy backend with a
    # warning instead of crashing mid-solve. Compiled probes land in CuPy's
    # on-disk kernel cache, so the cost after the first run is negligible.
    try:
        float(cp.arange(2, dtype=cp.float32).sum())
        cp.RawKernel(_KERNEL_SOURCE, "diffusion_step").compile()
    except Exception as e:  # pragma: no cover - environment-dependent
        import warnings

        warnings.warn(
            f"CuPy is installed but cannot compile CUDA kernels ({e}); "
            "falling back to the NumPy solver. Install 'cupy-cuda12x[ctk]' "
            "or set CUDA_PATH to enable the GPU backend."
        )
        cp = None
        HAVE_CUPY = False


class DiffusionSolver:
    """Ping-pong forward-Euler solver over grid layout ``[x][y][z-vertical]``."""

    def __init__(self, grid: np.ndarray, luts, dt: float, voxel_size: float, ground_id: int):
        if grid.dtype != np.uint8:
            raise ValueError("grid must be uint8 material ids")
        self.dims = grid.shape
        self.dt = float(dt)
        self.dx_sq = float(voxel_size) ** 2
        self.ground_id = int(ground_id)
        self.backend = "cupy" if HAVE_CUPY else "numpy"

        if HAVE_CUPY:
            self._kernel = cp.RawKernel(_KERNEL_SOURCE, "diffusion_step")
            self.grid = cp.asarray(grid)
            self.u = cp.zeros(self.dims, dtype=cp.float32)
            self.u_new = cp.zeros_like(self.u)
            self.d_x = cp.asarray(luts.d_x)
            self.d_y = cp.asarray(luts.d_y)
            self.d_z = cp.asarray(luts.d_z)
            self.decay = cp.asarray(luts.decay)
            params_dtype = np.dtype(
                [
                    ("dim_x", np.int32),
                    ("dim_y", np.int32),
                    ("dim_z", np.int32),
                    ("dt", np.float32),
                    ("dx_sq", np.float32),
                    ("ground_id", np.uint8),
                ],
                align=True,
            )
            p = np.zeros(1, dtype=params_dtype)
            p["dim_x"], p["dim_y"], p["dim_z"] = self.dims
            p["dt"] = self.dt
            p["dx_sq"] = self.dx_sq
            p["ground_id"] = self.ground_id
            self._params = cp.asarray(p.view(np.uint8))
            total = int(np.prod(self.dims))
            self._block = 256
            self._grid_size = (total + self._block - 1) // self._block
        else:
            self.grid = grid
            self.u = np.zeros(self.dims, dtype=np.float32)
            self.u_new = np.zeros_like(self.u)
            # Per-voxel coefficient fields (fast vectorized lookup).
            self._dxf = luts.d_x[grid]
            self._dyf = luts.d_y[grid]
            self._dzf = luts.d_z[grid]
            self._decayf = np.minimum(luts.decay[grid] * self.dt, 1.0)
            self._not_ground = grid != self.ground_id

    def inject(self, positions, energy: float):
        for x, y, z in positions:
            self.u[int(x), int(y), int(z)] = energy

    def step(self):
        if HAVE_CUPY:
            self._kernel(
                (self._grid_size,),
                (self._block,),
                (self.u, self.grid, self.d_x, self.d_y, self.d_z, self.decay, self._params, self.u_new),
            )
            self.u, self.u_new = self.u_new, self.u
            return

        # NumPy path: identical update, vectorized over the interior.
        u = self.u
        flux = np.zeros_like(u)

        def axis_flux(d_field, axis):
            # Face-averaged diffusion between each voxel and its +/- neighbor;
            # ground neighbors are excluded from the flux (Dirichlet wall).
            d_avg_plus = 0.5 * (d_field + np.roll(d_field, -1, axis=axis))
            d_avg_minus = 0.5 * (d_field + np.roll(d_field, 1, axis=axis))
            u_plus = np.roll(u, -1, axis=axis)
            u_minus = np.roll(u, 1, axis=axis)
            ng_plus = np.roll(self._not_ground, -1, axis=axis)
            ng_minus = np.roll(self._not_ground, 1, axis=axis)
            return (
                d_avg_plus * (u_plus - u) * ng_plus + d_avg_minus * (u_minus - u) * ng_minus
            ) / self.dx_sq

        flux += axis_flux(self._dxf, 0)
        flux += axis_flux(self._dyf, 1)
        flux += axis_flux(self._dzf, 2)

        u_new = u * (1.0 - self._decayf) + self.dt * flux
        np.maximum(u_new, 0.0, out=u_new)
        # Dirichlet boundaries: domain border and ground voxels.
        u_new[0, :, :] = u_new[-1, :, :] = 0.0
        u_new[:, 0, :] = u_new[:, -1, :] = 0.0
        u_new[:, :, 0] = u_new[:, :, -1] = 0.0
        u_new[~self._not_ground] = 0.0
        self.u, self.u_new = u_new, self.u

    def total_energy(self) -> float:
        if HAVE_CUPY:
            return float(self.u.sum().get())
        return float(self.u.sum())

    def sample(self, positions) -> list[float]:
        out = []
        for x, y, z in positions:
            v = self.u[int(x), int(y), int(z)]
            out.append(float(v.get()) if HAVE_CUPY else float(v))
        return out
