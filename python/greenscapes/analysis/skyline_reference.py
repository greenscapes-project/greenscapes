"""Reference implementation of the skyline flatness and periodicity metrics.

NumPy/SciPy implementation of the descriptors in the paper's Sec. "Skyline
flatness and periodicity": flatness combines the standard deviation, mean
absolute first difference, and RMS second difference of the detrended skyline
into an exp(-x) score; periodicity averages the dominant-frequency power
ratio of the FFT with the strongest autocorrelation peak around the implied
wavelength. The engine computes the same metrics in Rust during optimization
(engine/src/metrics/skyline.rs); this module is kept as an independent
reference for validation.
"""

from __future__ import annotations

from dataclasses import dataclass

import numpy as np
from scipy import signal
from scipy.signal import find_peaks


@dataclass
class FlatnessMetrics:
    """
    Flatness metrics for a 1D skyline profile.

    The profile is detrended by a best-fit line; metrics are computed on the residual.
    """

    slope: float
    intercept: float

    std_px: float
    rmse_px: float
    tv_px_per_step: float
    curvature_rms_px: float

    std_norm: float
    tv_norm: float
    curvature_norm: float

    flatness_score: float


@dataclass
class PeriodicityMetrics:
    """
    Periodicity metrics for a 1D skyline profile.

    `combined_p` is the main scalar score used by the optimizer.
    """

    fft_peak_ratio: float
    dominant_frequency_cyc_per_px: float
    dominant_wavelength_px: float
    acf_peak: float
    acf_peak_lag_px: int
    combined_p: float


def compute_flatness(
    x: np.ndarray,
    y: np.ndarray,
    *,
    flat_scale_px: float = 50.0,
    w1: float = 1.0,
    w2: float = 2.0,
    w3: float = 2.0,
) -> FlatnessMetrics:
    """
    Compute flatness metrics and a single flatness score in [0, 1].

    The score is an exponential penalty on (normalized) residual energy:
      flatness_score = exp( - (w1*std_norm + w2*tv_norm + w3*curvature_norm) )
    """
    a, b = np.polyfit(x, y, deg=1)
    trend = a * x + b
    z = y - trend
    z = z - np.mean(z)

    std_px = float(np.std(z))
    rmse_px = float(np.sqrt(np.mean(z**2)))

    dz = np.diff(z)
    tv_px_per_step = float(np.mean(np.abs(dz))) if dz.size else 0.0

    d2z = np.diff(z, n=2)
    curvature_rms_px = float(np.sqrt(np.mean(d2z**2))) if d2z.size else 0.0

    s = float(max(1e-6, flat_scale_px))
    std_norm = std_px / s
    tv_norm = tv_px_per_step / s
    curvature_norm = curvature_rms_px / s

    xscore = float(w1) * std_norm + float(w2) * tv_norm + float(w3) * curvature_norm
    flatness_score = float(np.exp(-xscore))

    return FlatnessMetrics(
        slope=float(a),
        intercept=float(b),
        std_px=std_px,
        rmse_px=rmse_px,
        tv_px_per_step=tv_px_per_step,
        curvature_rms_px=curvature_rms_px,
        std_norm=float(std_norm),
        tv_norm=float(tv_norm),
        curvature_norm=float(curvature_norm),
        flatness_score=flatness_score,
    )


def compute_periodicity(x: np.ndarray, y: np.ndarray, flat: FlatnessMetrics) -> PeriodicityMetrics:
    """
    Compute periodicity metrics and a single periodicity score in [0, 1].

    We detrend using the flatness line fit, then combine:
    - FFT dominant peak energy ratio
    - ACF peak near the dominant wavelength
    """
    trend = flat.slope * x + flat.intercept
    z = y - trend
    z = z - np.mean(z)

    n = len(z)
    if n < 32:
        return PeriodicityMetrics(0.0, 0.0, float("inf"), 0.0, 0, 0.0)

    fft = np.fft.rfft(z)
    power = (np.abs(fft) ** 2)
    freqs = np.fft.rfftfreq(n, d=1.0)

    power_no_dc = power.copy()
    power_no_dc[0] = 0.0
    dom_idx = int(np.argmax(power_no_dc))
    dom_freq = float(freqs[dom_idx])

    total = float(np.sum(power_no_dc))
    peak = float(power_no_dc[dom_idx])
    peak_ratio = peak / total if total > 0 else 0.0

    dom_wavelength = (1.0 / dom_freq) if dom_freq > 0 else float("inf")

    acf_full = signal.correlate(z, z, mode="full", method="fft")
    acf = acf_full[acf_full.size // 2 :]
    if acf[0] > 0:
        acf = acf / acf[0]

    if np.isfinite(dom_wavelength):
        lo = int(max(5, 0.5 * dom_wavelength))
        hi = int(min(len(acf) - 1, 1.5 * dom_wavelength))
    else:
        lo = 20
        hi = min(len(acf) - 1, n // 2)

    if hi <= lo + 5:
        acf_peak, acf_lag = 0.0, 0
    else:
        segment = acf[lo:hi]
        peaks, _ = find_peaks(segment, prominence=0.05)
        if len(peaks) == 0:
            rel = int(np.argmax(segment))
            acf_lag = lo + rel
            acf_peak = float(acf[acf_lag])
        else:
            best = peaks[np.argmax(segment[peaks])]
            acf_lag = lo + int(best)
            acf_peak = float(acf[acf_lag])

    combined = 0.5 * (float(peak_ratio) + max(0.0, float(acf_peak)))

    return PeriodicityMetrics(
        fft_peak_ratio=float(peak_ratio),
        dominant_frequency_cyc_per_px=float(dom_freq),
        dominant_wavelength_px=float(dom_wavelength),
        acf_peak=float(acf_peak),
        acf_peak_lag_px=int(acf_lag),
        combined_p=float(combined),
    )


