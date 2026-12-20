#pragma once
// Listening descriptors for offline renders: integrated loudness (ITU-R BS.1770-4), peak and
// clipping, silent spans, and how a per-window control value tracks level and brightness.
#include <algorithm>
#include <cmath>
#include <complex>
#include <cstdint>
#include <numbers>
#include <optional>
#include <vector>

namespace blokdust::analysis {

struct Biquad {
  double b0 = 1, b1 = 0, b2 = 0, a1 = 0, a2 = 0;
  double z1 = 0, z2 = 0;
  double process(double x) {
    const double y = b0 * x + z1;
    z1 = b1 * x - a1 * y + z2;
    z2 = b2 * x - a2 * y;
    return y;
  }
};

inline Biquad kWeightingShelf(double sr) {
  const double f0 = 1681.974450955533, gainDb = 3.999843853973347, quality = 0.7071752369554196;
  const double k = std::tan(std::numbers::pi * f0 / sr);
  const double vh = std::pow(10.0, gainDb / 20.0), vb = std::pow(vh, 0.4996667741545416);
  const double a0 = 1.0 + k / quality + k * k;
  return {(vh + vb * k / quality + k * k) / a0, 2.0 * (k * k - vh) / a0,
          (vh - vb * k / quality + k * k) / a0, 2.0 * (k * k - 1.0) / a0,
          (1.0 - k / quality + k * k) / a0};
}

inline Biquad kWeightingHighPass(double sr) {
  const double f0 = 38.13547087602444, quality = 0.5003270373238773;
  const double k = std::tan(std::numbers::pi * f0 / sr);
  const double a0 = 1.0 + k / quality + k * k;
  return {1.0, -2.0, 1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / quality + k * k) / a0};
}

inline std::optional<double> integratedLufs(const std::vector<float>& left,
                                            const std::vector<float>& right, double sr) {
  std::vector<double> power[2];
  const std::vector<float>* channels[2] = {&left, &right};
  for (int c = 0; c < 2; ++c) {
    Biquad shelf = kWeightingShelf(sr), highPass = kWeightingHighPass(sr);
    power[c].resize(channels[c]->size());
    for (std::size_t i = 0; i < channels[c]->size(); ++i) {
      const double y = highPass.process(shelf.process((*channels[c])[i]));
      power[c][i] = y * y;
    }
  }
  const auto block = static_cast<std::size_t>(std::llround(0.4 * sr));
  const auto hop = static_cast<std::size_t>(std::llround(0.1 * sr));
  std::vector<double> blocks;
  for (std::size_t at = 0; block > 0 && at + block <= left.size(); at += hop) {
    double sum = 0;
    for (const auto& channel : power)
      for (std::size_t i = at; i < at + block; ++i)
        sum += channel[i];
    blocks.push_back(sum / double(block));
  }
  const auto loudness = [](double z) {
    return -0.691 + 10.0 * std::log10(z);
  };
  const auto gatedMean = [&](double gate) {
    double sum = 0;
    int n = 0;
    for (const double z : blocks)
      if (z > 0 && loudness(z) > gate) {
        sum += z;
        ++n;
      }
    return n ? std::optional<double>(sum / n) : std::nullopt;
  };
  const auto absolute = gatedMean(-70.0);
  if (!absolute)
    return std::nullopt;
  const auto relative = gatedMean(std::max(-70.0, loudness(*absolute) - 10.0));
  return relative ? std::optional<double>(loudness(*relative)) : std::nullopt;
}

struct Span {
  std::int64_t start, end;
};

/// Spans where both channels stay below `threshold` for at least `minFrames`, found on
/// `window`-frame steps.
inline std::vector<Span> silentSpans(const std::vector<float>& left,
                                     const std::vector<float>& right, std::int64_t window,
                                     std::int64_t minFrames, double threshold) {
  std::vector<Span> spans;
  const auto frames = static_cast<std::int64_t>(left.size());
  std::int64_t start = -1;
  for (std::int64_t at = 0; at < frames; at += window) {
    const std::int64_t end = std::min(frames, at + window);
    double peak = 0;
    for (std::int64_t i = at; i < end; ++i)
      peak = std::max(
          {peak, double(std::abs(left[std::size_t(i)])), double(std::abs(right[std::size_t(i)]))});
    if (peak < threshold) {
      if (start < 0)
        start = at;
    } else if (start >= 0) {
      if (at - start >= minFrames)
        spans.push_back({start, at});
      start = -1;
    }
  }
  if (start >= 0 && frames - start >= minFrames)
    spans.push_back({start, frames});
  return spans;
}

inline void fft(std::vector<std::complex<double>>& bins) {
  const std::size_t n = bins.size();
  for (std::size_t i = 1, j = 0; i < n; ++i) {
    std::size_t bit = n >> 1;
    for (; j & bit; bit >>= 1)
      j ^= bit;
    j ^= bit;
    if (i < j)
      std::swap(bins[i], bins[j]);
  }
  for (std::size_t len = 2; len <= n; len <<= 1) {
    const double angle = -2.0 * std::numbers::pi / double(len);
    const std::complex<double> step(std::cos(angle), std::sin(angle));
    for (std::size_t i = 0; i < n; i += len) {
      std::complex<double> twiddle(1.0);
      for (std::size_t k = 0; k < len / 2; ++k) {
        const auto even = bins[i + k], odd = bins[i + k + len / 2] * twiddle;
        bins[i + k] = even + odd;
        bins[i + k + len / 2] = even - odd;
        twiddle *= step;
      }
    }
  }
}

struct Window {
  std::int64_t centre;
  double rms;
  double centroid;  // Hz; 0 when the window is silent
};

/// Level and spectral centroid of the mono mix on `size`-frame Hann windows (size a power of two)
/// every `hop` frames.
inline std::vector<Window> windows(const std::vector<float>& left, const std::vector<float>& right,
                                   double sr, std::size_t size, std::size_t hop) {
  std::vector<Window> out;
  std::vector<double> hann(size);
  for (std::size_t i = 0; i < size; ++i)
    hann[i] = 0.5 - 0.5 * std::cos(2.0 * std::numbers::pi * double(i) / double(size));
  std::vector<std::complex<double>> bins(size);
  for (std::size_t at = 0; at + size <= left.size(); at += hop) {
    double sumSq = 0;
    for (std::size_t i = 0; i < size; ++i) {
      const double x = 0.5 * (double(left[at + i]) + double(right[at + i]));
      sumSq += x * x;
      bins[i] = x * hann[i];
    }
    fft(bins);
    double weighted = 0, total = 0;
    for (std::size_t k = 1; k < size / 2; ++k) {
      const double magnitude = std::abs(bins[k]);
      weighted += magnitude * double(k) * sr / double(size);
      total += magnitude;
    }
    out.push_back({static_cast<std::int64_t>(at + size / 2), std::sqrt(sumSq / double(size)),
                   total > 0 ? weighted / total : 0.0});
  }
  return out;
}

/// Pearson correlation; none for fewer than three pairs or a constant series.
inline std::optional<double> correlation(const std::vector<double>& xs,
                                         const std::vector<double>& ys) {
  const std::size_t n = std::min(xs.size(), ys.size());
  if (n < 3)
    return std::nullopt;
  double meanX = 0, meanY = 0;
  for (std::size_t i = 0; i < n; ++i) {
    meanX += xs[i];
    meanY += ys[i];
  }
  meanX /= double(n);
  meanY /= double(n);
  double sab = 0, saa = 0, sbb = 0;
  for (std::size_t i = 0; i < n; ++i) {
    sab += (xs[i] - meanX) * (ys[i] - meanY);
    saa += (xs[i] - meanX) * (xs[i] - meanX);
    sbb += (ys[i] - meanY) * (ys[i] - meanY);
  }
  if (saa <= 0 || sbb <= 0)
    return std::nullopt;
  return sab / std::sqrt(saa * sbb);
}

}  // namespace blokdust::analysis
