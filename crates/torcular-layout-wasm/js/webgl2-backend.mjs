// WebGL2 f32 inference backend (int8 weights dequantized in-shader):
// 1x1 and direct 3x3 (stride 1/2, pad 1) convolutions. Synchronous host hooks
// called from wasm; falls back (returns 0) whenever WebGL2, RGBA32F render
// targets, RGBA8I integer textures, MRT, or the required texture sizes are
// unavailable.

const VERT_SRC = `#version 300 es
void main() {
  vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;

// Pass 1: each fragment computes 4 output channels x 4 spatial positions.
// Inputs: uWeights RGBA8I [K/4, M], uInput RGBA32F [N/4, K],
// uScaleBias RG32F [M, 1] (scale, bias per output channel).
const CONV_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform int uK;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int m0 = fc.y * 4;
  int k4 = uK / 4;
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int kg = 0; kg < k4; ++kg) {
    vec4 w0 = vec4(texelFetch(uWeights, ivec2(kg, m0), 0));
    vec4 w1 = vec4(texelFetch(uWeights, ivec2(kg, m0 + 1), 0));
    vec4 w2 = vec4(texelFetch(uWeights, ivec2(kg, m0 + 2), 0));
    vec4 w3 = vec4(texelFetch(uWeights, ivec2(kg, m0 + 3), 0));
    int k0 = kg * 4;
    vec4 x0 = texelFetch(uInput, ivec2(ng, k0), 0);
    vec4 x1 = texelFetch(uInput, ivec2(ng, k0 + 1), 0);
    vec4 x2 = texelFetch(uInput, ivec2(ng, k0 + 2), 0);
    vec4 x3 = texelFetch(uInput, ivec2(ng, k0 + 3), 0);
    a0 += w0.x * x0 + w0.y * x1 + w0.z * x2 + w0.w * x3;
    a1 += w1.x * x0 + w1.y * x1 + w1.z * x2 + w1.w * x3;
    a2 += w2.x * x0 + w2.y * x1 + w2.z * x2 + w2.w * x3;
    a3 += w3.x * x0 + w3.y * x1 + w3.z * x2 + w3.w * x3;
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;

// Pass 2: transpose the four MRT tiles into one RGBA32F [N/4, M] texture
// whose readPixels output is exactly NCHW f32.
const PACK_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform int uAct;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int mg = fc.y >> 2;
  int j = fc.y & 3;
  vec4 v;
  if (j == 0) {
    v = texelFetch(uA0, ivec2(fc.x, mg), 0);
  } else if (j == 1) {
    v = texelFetch(uA1, ivec2(fc.x, mg), 0);
  } else if (j == 2) {
    v = texelFetch(uA2, ivec2(fc.x, mg), 0);
  } else {
    v = texelFetch(uA3, ivec2(fc.x, mg), 0);
  }
  if (uAct == 1) {
    v = max(v, vec4(0.0));
  } else if (uAct == 2) {
    vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
    v = v / (vec4(1.0) + e);
  }
  o = v;
}`;

// Direct 3x3 (stride 1 or 2, pad 1) convolution: 4 output channels x 4
// flattened output pixels per fragment. Input is an NHWC4 atlas in RGBA32F
// (2048-pixel rows); weights are int8 tap-major RGBA8I [in_c/4, 9*out_c].
const CONV3_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform int uInW;
uniform int uInH;
uniform int uOutW;
uniform int uStride;
uniform int uCG;
uniform int uM;
uniform int uPixRows;
uniform int uCGOffset;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
vec4 fetchX(int cg, int ix, int iy) {
  int p = iy * uInW + ix;
  int tx = p & 2047;
  int ty = p >> 11;
  return texelFetch(uInput, ivec2(tx, (cg + uCGOffset) * uPixRows + ty), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int m0 = fc.y * 4;
  int n0 = ng * 4;
  int oxs[4];
  int oys[4];
  for (int t = 0; t < 4; ++t) {
    int n = n0 + t;
    int oy = n / uOutW;
    oxs[t] = n - oy * uOutW;
    oys[t] = oy;
  }
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int tap = 0; tap < 9; ++tap) {
    int ky = tap / 3 - 1;
    int kx = tap - (ky + 1) * 3 - 1;
    int ix0 = oxs[0] * uStride + kx;
    int iy0 = oys[0] * uStride + ky;
    int ix1 = oxs[1] * uStride + kx;
    int iy1 = oys[1] * uStride + ky;
    int ix2 = oxs[2] * uStride + kx;
    int iy2 = oys[2] * uStride + ky;
    int ix3 = oxs[3] * uStride + kx;
    int iy3 = oys[3] * uStride + ky;
    bool ok0 = ix0 >= 0 && ix0 < uInW && iy0 >= 0 && iy0 < uInH;
    bool ok1 = ix1 >= 0 && ix1 < uInW && iy1 >= 0 && iy1 < uInH;
    bool ok2 = ix2 >= 0 && ix2 < uInW && iy2 >= 0 && iy2 < uInH;
    bool ok3 = ix3 >= 0 && ix3 < uInW && iy3 >= 0 && iy3 < uInH;
    int wrow = tap * uM + m0;
    for (int cg = 0; cg < uCG; ++cg) {
      vec4 x0 = ok0 ? fetchX(cg, ix0, iy0) : vec4(0.0);
      vec4 x1 = ok1 ? fetchX(cg, ix1, iy1) : vec4(0.0);
      vec4 x2 = ok2 ? fetchX(cg, ix2, iy2) : vec4(0.0);
      vec4 x3 = ok3 ? fetchX(cg, ix3, iy3) : vec4(0.0);
      vec4 c0 = vec4(x0.x, x1.x, x2.x, x3.x);
      vec4 c1 = vec4(x0.y, x1.y, x2.y, x3.y);
      vec4 c2 = vec4(x0.z, x1.z, x2.z, x3.z);
      vec4 c3 = vec4(x0.w, x1.w, x2.w, x3.w);
      vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, wrow), 0));
      vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 1), 0));
      vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 2), 0));
      vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 3), 0));
      a0 += w0.x * c0 + w0.y * c1 + w0.z * c2 + w0.w * c3;
      a1 += w1.x * c0 + w1.y * c1 + w1.z * c2 + w1.w * c3;
      a2 += w2.x * c0 + w2.y * c1 + w2.z * c2 + w2.w * c3;
      a3 += w3.x * c0 + w3.y * c1 + w3.z * c2 + w3.w * c3;
    }
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;




// Matrix-layout texture [wN, inC] (RGBA = 4 spatial values per channel) to
// NHWC4 atlas texture (2048-pixel rows, RGBA = 4 channels per spatial pixel).
const MATRIX_TO_ATLAS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uIn;
uniform int uPixRows;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int row = fc.y % uPixRows;
  int cg = fc.y / uPixRows;
  int p = row * 2048 + fc.x;
  int ng = p >> 2;
  int lane = p & 3;
  float r = pick(texelFetch(uIn, ivec2(ng, cg * 4), 0), lane);
  float g = pick(texelFetch(uIn, ivec2(ng, cg * 4 + 1), 0), lane);
  float b = pick(texelFetch(uIn, ivec2(ng, cg * 4 + 2), 0), lane);
  float a = pick(texelFetch(uIn, ivec2(ng, cg * 4 + 3), 0), lane);
  o = vec4(r, g, b, a);
}`;

// Sum two conv outputs + silu written directly as an NHWC4 atlas texture.
const PACK_SUM_SILU_ATLAS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform sampler2D uB0;
uniform sampler2D uB1;
uniform sampler2D uB2;
uniform sampler2D uB3;
uniform int uPixRows;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int row = fc.y % uPixRows;
  int cg = fc.y / uPixRows;
  int p = row * 2048 + fc.x;
  int ng = p >> 2;
  int lane = p & 3;
  ivec2 ac = ivec2(ng, cg);
  float v0 = pick(texelFetch(uA0, ac, 0), lane) + pick(texelFetch(uB0, ac, 0), lane);
  float v1 = pick(texelFetch(uA1, ac, 0), lane) + pick(texelFetch(uB1, ac, 0), lane);
  float v2 = pick(texelFetch(uA2, ac, 0), lane) + pick(texelFetch(uB2, ac, 0), lane);
  float v3 = pick(texelFetch(uA3, ac, 0), lane) + pick(texelFetch(uB3, ac, 0), lane);
  vec4 v = vec4(v0, v1, v2, v3);
  vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
  o = v / (vec4(1.0) + e);
}`;

// Sum two conv outputs + silu + add a third matrix-layout residual texture.
const PACK_SUM_SILU_ADD_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform sampler2D uB0;
uniform sampler2D uB1;
uniform sampler2D uB2;
uniform sampler2D uB3;
uniform sampler2D uAdd;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int mg = fc.y >> 2;
  int j = fc.y & 3;
  vec4 a;
  vec4 b;
  if (j == 0) {
    a = texelFetch(uA0, ivec2(fc.x, mg), 0);
    b = texelFetch(uB0, ivec2(fc.x, mg), 0);
  } else if (j == 1) {
    a = texelFetch(uA1, ivec2(fc.x, mg), 0);
    b = texelFetch(uB1, ivec2(fc.x, mg), 0);
  } else if (j == 2) {
    a = texelFetch(uA2, ivec2(fc.x, mg), 0);
    b = texelFetch(uB2, ivec2(fc.x, mg), 0);
  } else {
    a = texelFetch(uA3, ivec2(fc.x, mg), 0);
    b = texelFetch(uB3, ivec2(fc.x, mg), 0);
  }
  vec4 v = a + b;
  vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
  o = v / (vec4(1.0) + e) + texelFetch(uAdd, ivec2(fc.x, fc.y), 0);
}`;

// Sum two conv outputs (A + B) and apply silu in one pass:
// A/B are the 4 MRT sets of two 4oc x 4px conv outputs for the same input.
const PACK_SUM_SILU_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform sampler2D uB0;
uniform sampler2D uB1;
uniform sampler2D uB2;
uniform sampler2D uB3;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int mg = fc.y >> 2;
  int j = fc.y & 3;
  vec4 a;
  vec4 b;
  if (j == 0) {
    a = texelFetch(uA0, ivec2(fc.x, mg), 0);
    b = texelFetch(uB0, ivec2(fc.x, mg), 0);
  } else if (j == 1) {
    a = texelFetch(uA1, ivec2(fc.x, mg), 0);
    b = texelFetch(uB1, ivec2(fc.x, mg), 0);
  } else if (j == 2) {
    a = texelFetch(uA2, ivec2(fc.x, mg), 0);
    b = texelFetch(uB2, ivec2(fc.x, mg), 0);
  } else {
    a = texelFetch(uA3, ivec2(fc.x, mg), 0);
    b = texelFetch(uB3, ivec2(fc.x, mg), 0);
  }
  vec4 v = a + b;
  vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
  o = v / (vec4(1.0) + e);
}`;




// Deformable cross-attention value sampling: encoder state texture [dim/4,
// tokens] (token-major rows) sampled at 12 points per query/head; output
// per-channel-group weighted sum texture [dim/4+1, queries*8] with the last
// column holding the coefficient sum for bias.
const VALUE_SAMPLE_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uEnc;
uniform sampler2D uRects;
uniform sampler2D uOffsets;
uniform sampler2D uWeights;
uniform int uCG;
uniform int uH0;
uniform int uW0;
uniform int uS0;
uniform int uH1;
uniform int uW1;
uniform int uS1;
uniform int uH2;
uniform int uW2;
uniform int uS2;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int cg = fc.x;
  int idx = fc.y;
  int q = idx >> 3;
  int h = idx & 7;
  vec4 rect = texelFetch(uRects, ivec2(0, q), 0);
  float cx = rect.x;
  float cy = rect.y;
  float rw = rect.z;
  float rh = rect.w;
  int mhs[3];
  int mws[3];
  int sts[3];
  mhs[0] = uH0;
  mhs[1] = uH1;
  mhs[2] = uH2;
  mws[0] = uW0;
  mws[1] = uW1;
  mws[2] = uW2;
  sts[0] = uS0;
  sts[1] = uS1;
  sts[2] = uS2;
  bool isSum = cg == uCG;
  float wsum = 0.0;
  vec4 acc = vec4(0.0);
  for (int pt = 0; pt < 12; ++pt) {
    int level = pt >> 2;
    int mh = mhs[level];
    int mw = mws[level];
    int start = sts[level];
    float w = pick(texelFetch(uWeights, ivec2(pt >> 2, idx), 0), pt & 3);
    int so = pt * 2;
    float ox = pick(texelFetch(uOffsets, ivec2(so >> 2, idx), 0), so & 3);
    int so1 = so + 1;
    float oy = pick(texelFetch(uOffsets, ivec2(so1 >> 2, idx), 0), so1 & 3);
    float fx = (cx + ox * rw / 8.0) * float(mw) - 0.5;
    float fy = (cy + oy * rh / 8.0) * float(mh) - 0.5;
    int x0 = int(floor(fx));
    int y0 = int(floor(fy));
    float dx = fx - float(x0);
    float dy = fy - float(y0);
    int xs[4];
    int ys[4];
    float coeffs[4];
    xs[0] = x0;
    xs[1] = x0 + 1;
    xs[2] = x0;
    xs[3] = x0 + 1;
    ys[0] = y0;
    ys[1] = y0;
    ys[2] = y0 + 1;
    ys[3] = y0 + 1;
    coeffs[0] = (1.0 - dx) * (1.0 - dy);
    coeffs[1] = dx * (1.0 - dy);
    coeffs[2] = (1.0 - dx) * dy;
    coeffs[3] = dx * dy;
    for (int c = 0; c < 4; ++c) {
      int px = xs[c];
      int py = ys[c];
      if (px < 0 || py < 0 || px >= mw || py >= mh) continue;
      float scale = w * coeffs[c];
      if (scale == 0.0) continue;
      wsum += scale;
      if (!isSum) {
        int token = start + py * mw + px;
        acc += scale * texelFetch(uEnc, ivec2(cg, token), 0);
      }
    }
  }
  if (isSum) {
    o = vec4(wsum, 0.0, 0.0, 0.0);
  } else {
    o = acc;
  }
}`;

// Project sampled encoder states per query/head with the value projection
// weights, writing context tokens [queries][dim] (texture [dim/4, queries]).
const VALUE_PROJECT_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform sampler2D uS;
uniform isampler2D uWeights;
uniform sampler2D uScaleBias;
uniform int uInCG;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int g = fc.x;
  int q = fc.y;
  int h = g >> 3;
  int idx = q * 8 + h;
  int oc0 = g * 4;
  float a0 = 0.0;
  float a1 = 0.0;
  float a2 = 0.0;
  float a3 = 0.0;
  for (int cg = 0; cg < uInCG; ++cg) {
    vec4 s = texelFetch(uS, ivec2(cg, idx), 0);
    vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, oc0), 0));
    vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 1), 0));
    vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 2), 0));
    vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 3), 0));
    a0 += dot(s, w0);
    a1 += dot(s, w1);
    a2 += dot(s, w2);
    a3 += dot(s, w3);
  }
  float wsum = texelFetch(uS, ivec2(uInCG, idx), 0).x;
  vec2 sb0 = texelFetch(uScaleBias, ivec2(oc0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(oc0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(oc0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(oc0 + 3, 0), 0).rg;
  o = vec4(
    a0 * sb0.x + sb0.y * wsum,
    a1 * sb1.x + sb1.y * wsum,
    a2 * sb2.x + sb2.y * wsum,
    a3 * sb3.x + sb3.y * wsum
  );
}`;


// Token-major linear projection: input texture [inCG, tokens] RGBA (4 channels
// per texel) -> output texture [outCG, tokens] using int8 weights RGBA8I
// [inCG, outC] and scale/bias RG32F [outC, 1].
const ATT_PROJ_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform sampler2D uIn;
uniform isampler2D uWeights;
uniform sampler2D uScaleBias;
uniform int uInCG;
uniform int uAct;
out vec4 o;
float geluF(float x) {
  float ax = abs(x);
  float t = 1.0 / (1.0 + 0.3275911 * ax);
  float poly = 1.061405429 * t - 1.453152027;
  poly = poly * t + 1.421413741;
  poly = poly * t - 0.284496736;
  poly = poly * t + 0.254829592;
  float y = 1.0 - poly * t * exp(-ax * ax);
  float e = x < 0.0 ? -y : y;
  return 0.5 * x * (1.0 + e);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ocg = fc.x;
  int t = fc.y;
  int oc0 = ocg * 4;
  float a0 = 0.0;
  float a1 = 0.0;
  float a2 = 0.0;
  float a3 = 0.0;
  for (int cg = 0; cg < uInCG; ++cg) {
    vec4 x = texelFetch(uIn, ivec2(cg, t), 0);
    vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, oc0), 0));
    vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 1), 0));
    vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 2), 0));
    vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, oc0 + 3), 0));
    a0 += dot(x, w0);
    a1 += dot(x, w1);
    a2 += dot(x, w2);
    a3 += dot(x, w3);
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(oc0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(oc0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(oc0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(oc0 + 3, 0), 0).rg;
  vec4 r = vec4(
    a0 * sb0.x + sb0.y,
    a1 * sb1.x + sb1.y,
    a2 * sb2.x + sb2.y,
    a3 * sb3.x + sb3.y
  );
  if (uAct == 1) {
    r = max(r, vec4(0.0));
  } else if (uAct == 2) {
    r = vec4(geluF(r.x), geluF(r.y), geluF(r.z), geluF(r.w));
  }
  o = r;
}`;

// Q/K^T scaled scores: output texture [ceil(tokens/4), tokens*8] holding 4
// key scores per texel for each (query, head).
const ATT_SCORE_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uQ;
uniform sampler2D uK;
uniform int uTokens;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int kg = fc.x;
  int t = fc.y;
  int q = t >> 3;
  int h = t & 7;
  int k0 = kg * 4;
  bool b0 = k0 < uTokens;
  bool b1 = k0 + 1 < uTokens;
  bool b2 = k0 + 2 < uTokens;
  bool b3 = k0 + 3 < uTokens;
  float s0 = 0.0;
  float s1 = 0.0;
  float s2 = 0.0;
  float s3 = 0.0;
  for (int dg = 0; dg < 8; ++dg) {
    int cg = h * 8 + dg;
    vec4 qv = texelFetch(uQ, ivec2(cg, q), 0);
    if (b0) s0 += dot(qv, texelFetch(uK, ivec2(cg, k0), 0));
    if (b1) s1 += dot(qv, texelFetch(uK, ivec2(cg, k0 + 1), 0));
    if (b2) s2 += dot(qv, texelFetch(uK, ivec2(cg, k0 + 2), 0));
    if (b3) s3 += dot(qv, texelFetch(uK, ivec2(cg, k0 + 3), 0));
  }
  o = vec4(s0, s1, s2, s3) * 0.17677669529663687;
}`;

// Softmax row statistics: [max, sum] per (query, head) row.
const ATT_SOFTMAX_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uScore;
uniform int uTokens;
uniform int uKeyGroups;
out vec4 o;
void main() {
  int y = int(gl_FragCoord.y);
  float mx = -3.402823e38;
  for (int kg = 0; kg < uKeyGroups; ++kg) {
    int k0 = kg * 4;
    vec4 v = texelFetch(uScore, ivec2(kg, y), 0);
    if (k0 < uTokens) mx = max(mx, v.x);
    if (k0 + 1 < uTokens) mx = max(mx, v.y);
    if (k0 + 2 < uTokens) mx = max(mx, v.z);
    if (k0 + 3 < uTokens) mx = max(mx, v.w);
  }
  float sum = 0.0;
  for (int kg = 0; kg < uKeyGroups; ++kg) {
    int k0 = kg * 4;
    vec4 v = texelFetch(uScore, ivec2(kg, y), 0);
    if (k0 < uTokens) sum += exp(clamp(v.x - mx, -80.0, 80.0));
    if (k0 + 1 < uTokens) sum += exp(clamp(v.y - mx, -80.0, 80.0));
    if (k0 + 2 < uTokens) sum += exp(clamp(v.z - mx, -80.0, 80.0));
    if (k0 + 3 < uTokens) sum += exp(clamp(v.w - mx, -80.0, 80.0));
  }
  o = vec4(mx, sum, 0.0, 0.0);
}`;

// Softmax-weighted value sum: output context tokens [64, tokens].
const ATT_VALUE_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uScore;
uniform sampler2D uStats;
uniform sampler2D uV;
uniform int uTokens;
uniform int uKeyGroups;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int g = fc.x;
  int q = fc.y;
  int h = g >> 3;
  int y = q * 8 + h;
  vec4 st = texelFetch(uStats, ivec2(0, y), 0);
  float mx = st.x;
  float inv = 1.0 / st.y;
  vec4 acc = vec4(0.0);
  for (int kg = 0; kg < uKeyGroups; ++kg) {
    int k0 = kg * 4;
    vec4 sc = texelFetch(uScore, ivec2(kg, y), 0);
    if (k0 < uTokens) {
      float w = exp(clamp(sc.x - mx, -80.0, 80.0)) * inv;
      acc += w * texelFetch(uV, ivec2(g, k0), 0);
    }
    if (k0 + 1 < uTokens) {
      float w = exp(clamp(sc.y - mx, -80.0, 80.0)) * inv;
      acc += w * texelFetch(uV, ivec2(g, k0 + 1), 0);
    }
    if (k0 + 2 < uTokens) {
      float w = exp(clamp(sc.z - mx, -80.0, 80.0)) * inv;
      acc += w * texelFetch(uV, ivec2(g, k0 + 2), 0);
    }
    if (k0 + 3 < uTokens) {
      float w = exp(clamp(sc.w - mx, -80.0, 80.0)) * inv;
      acc += w * texelFetch(uV, ivec2(g, k0 + 3), 0);
    }
  }
  o = acc;
}`;

// Depthwise convolution on an NHWC4 atlas (groups == inC == outC):
// weights RGBA8I [inC/4, taps] holding 4 channel weights per texel.
const CONV_DW_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform int uInW;
uniform int uInH;
uniform int uOutW;
uniform int uStrideH;
uniform int uStrideW;
uniform int uPadH;
uniform int uPadW;
uniform int uDilH;
uniform int uDilW;
uniform int uTaps;
uniform int uKw;
uniform int uPixRows;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
vec4 fetchX(int cg, int ix, int iy) {
  int p = iy * uInW + ix;
  int tx = p & 2047;
  int ty = p >> 11;
  return texelFetch(uInput, ivec2(tx, cg * uPixRows + ty), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int cg = fc.y;
  int m0 = cg * 4;
  int n0 = ng * 4;
  int oxs[4];
  int oys[4];
  for (int t = 0; t < 4; ++t) {
    int n = n0 + t;
    int oy = n / uOutW;
    oxs[t] = n - oy * uOutW;
    oys[t] = oy;
  }
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int tap = 0; tap < uTaps; ++tap) {
    int ky = tap / uKw;
    int kx = tap - ky * uKw;
    int ix0 = oxs[0] * uStrideW + kx * uDilW - uPadW;
    int iy0 = oys[0] * uStrideH + ky * uDilH - uPadH;
    int ix1 = oxs[1] * uStrideW + kx * uDilW - uPadW;
    int iy1 = oys[1] * uStrideH + ky * uDilH - uPadH;
    int ix2 = oxs[2] * uStrideW + kx * uDilW - uPadW;
    int iy2 = oys[2] * uStrideH + ky * uDilH - uPadH;
    int ix3 = oxs[3] * uStrideW + kx * uDilW - uPadW;
    int iy3 = oys[3] * uStrideH + ky * uDilH - uPadH;
    bool ok0 = ix0 >= 0 && ix0 < uInW && iy0 >= 0 && iy0 < uInH;
    bool ok1 = ix1 >= 0 && ix1 < uInW && iy1 >= 0 && iy1 < uInH;
    bool ok2 = ix2 >= 0 && ix2 < uInW && iy2 >= 0 && iy2 < uInH;
    bool ok3 = ix3 >= 0 && ix3 < uInW && iy3 >= 0 && iy3 < uInH;
    vec4 x0 = ok0 ? fetchX(cg, ix0, iy0) : vec4(0.0);
    vec4 x1 = ok1 ? fetchX(cg, ix1, iy1) : vec4(0.0);
    vec4 x2 = ok2 ? fetchX(cg, ix2, iy2) : vec4(0.0);
    vec4 x3 = ok3 ? fetchX(cg, ix3, iy3) : vec4(0.0);
    vec4 c0 = vec4(x0.x, x1.x, x2.x, x3.x);
    vec4 c1 = vec4(x0.y, x1.y, x2.y, x3.y);
    vec4 c2 = vec4(x0.z, x1.z, x2.z, x3.z);
    vec4 c3 = vec4(x0.w, x1.w, x2.w, x3.w);
    vec4 w = vec4(texelFetch(uWeights, ivec2(cg, tap), 0));
    a0 += w.x * c0;
    a1 += w.y * c1;
    a2 += w.z * c2;
    a3 += w.w * c3;
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;

// Pack one MRT conv output with relu and add a matrix-layout residual texture.
const PACK_RELU_ADD_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform sampler2D uAdd;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int mg = fc.y >> 2;
  int j = fc.y & 3;
  vec4 v;
  if (j == 0) {
    v = texelFetch(uA0, ivec2(fc.x, mg), 0);
  } else if (j == 1) {
    v = texelFetch(uA1, ivec2(fc.x, mg), 0);
  } else if (j == 2) {
    v = texelFetch(uA2, ivec2(fc.x, mg), 0);
  } else {
    v = texelFetch(uA3, ivec2(fc.x, mg), 0);
  }
  o = max(v, vec4(0.0)) + texelFetch(uAdd, ivec2(fc.x, fc.y), 0);
}`;

// Pack one MRT conv output into an NHWC4 atlas region at channel-group offset
// uCGOffset, applying relu/silu; used by the GPU-resident backbone block.
const PACK_ATLAS_ACT_OFFSET_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform int uPixRows;
uniform int uCGOffset;
uniform int uAct;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int localY = fc.y - uCGOffset * uPixRows;
  int row = localY % uPixRows;
  int cg = localY / uPixRows;
  int p = row * 2048 + fc.x;
  int ng = p >> 2;
  int lane = p & 3;
  ivec2 ac = ivec2(ng, cg);
  float v0 = pick(texelFetch(uA0, ac, 0), lane);
  float v1 = pick(texelFetch(uA1, ac, 0), lane);
  float v2 = pick(texelFetch(uA2, ac, 0), lane);
  float v3 = pick(texelFetch(uA3, ac, 0), lane);
  vec4 v = vec4(v0, v1, v2, v3);
  if (uAct == 1) {
    v = max(v, vec4(0.0));
  } else if (uAct == 2) {
    vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
    v = v / (vec4(1.0) + e);
  }
  o = v;
}`;

const PACK_ATLAS_TILE_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform int uPixRows;
uniform int uRowStart;
uniform int uRowsThis;
uniform int uCGOffset;
uniform int uAct;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int cgGlobal = fc.y / uPixRows;
  int row = fc.y - cgGlobal * uPixRows;
  int cgRel = cgGlobal - uCGOffset;
  int r = row - uRowStart;
  if (r < 0 || r >= uRowsThis) discard;
  int local = r * 2048 + fc.x;
  int ng = local >> 2;
  int lane = local & 3;
  ivec2 ac = ivec2(ng, cgRel);
  float v0 = pick(texelFetch(uA0, ac, 0), lane);
  float v1 = pick(texelFetch(uA1, ac, 0), lane);
  float v2 = pick(texelFetch(uA2, ac, 0), lane);
  float v3 = pick(texelFetch(uA3, ac, 0), lane);
  vec4 v = vec4(v0, v1, v2, v3);
  if (uAct == 1) {
    v = max(v, vec4(0.0));
  } else if (uAct == 2) {
    vec4 e = exp(clamp(-v, vec4(-80.0), vec4(80.0)));
    v = v / (vec4(1.0) + e);
  }
  o = v;
}`;

const MAXPOOL_ATLAS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uIn;
uniform int uPixRows;
uniform int uInW;
uniform int uInH;
out vec4 o;
vec4 fetchP(int cg, int p) {
  int row = p / 2048;
  int col = p - row * 2048;
  return texelFetch(uIn, ivec2(col, cg * uPixRows + row), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int cg = fc.y / uPixRows;
  int row = fc.y - cg * uPixRows;
  int p = row * 2048 + fc.x;
  if (p >= uInW * uInH) {
    o = vec4(0.0);
    return;
  }
  int y = p / uInW;
  int x = p - y * uInW;
  int x2 = min(x + 1, uInW - 1);
  int y2 = min(y + 1, uInH - 1);
  vec4 a = fetchP(cg, p);
  vec4 b = fetchP(cg, y * uInW + x2);
  vec4 c = fetchP(cg, y2 * uInW + x);
  vec4 d = fetchP(cg, y2 * uInW + x2);
  o = max(max(a, b), max(c, d));
}`;

// General direct convolution (arbitrary kernel, stride, padding, dilation,
// channel counts not divisible by 4): same 4oc x 4px MRT layout and NHWC4
// atlas as CONV3_SRC, weights int8 tap-major RGBA8I [ceil(inC/4), taps*ceil(outC/4)].
const CONV_GEN_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform int uInW;
uniform int uInH;
uniform int uOutW;
uniform int uOutStart;
uniform int uStrideH;
uniform int uStrideW;
uniform int uPadH;
uniform int uPadW;
uniform int uDilH;
uniform int uDilW;
uniform int uTaps;
uniform int uKw;
uniform int uCG;
uniform int uM;
uniform int uPixRows;
uniform int uCGOffset;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
vec4 fetchX(int cg, int ix, int iy) {
  int p = iy * uInW + ix;
  int tx = p & 2047;
  int ty = p >> 11;
  return texelFetch(uInput, ivec2(tx, (cg + uCGOffset) * uPixRows + ty), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int m0 = fc.y * 4;
  int n0 = ng * 4 + uOutStart;
  int oxs[4];
  int oys[4];
  for (int t = 0; t < 4; ++t) {
    int n = n0 + t;
    int oy = n / uOutW;
    oxs[t] = n - oy * uOutW;
    oys[t] = oy;
  }
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int tap = 0; tap < uTaps; ++tap) {
    int ky = tap / uKw;
    int kx = tap - ky * uKw;
    int ix0 = oxs[0] * uStrideW + kx * uDilW - uPadW;
    int iy0 = oys[0] * uStrideH + ky * uDilH - uPadH;
    int ix1 = oxs[1] * uStrideW + kx * uDilW - uPadW;
    int iy1 = oys[1] * uStrideH + ky * uDilH - uPadH;
    int ix2 = oxs[2] * uStrideW + kx * uDilW - uPadW;
    int iy2 = oys[2] * uStrideH + ky * uDilH - uPadH;
    int ix3 = oxs[3] * uStrideW + kx * uDilW - uPadW;
    int iy3 = oys[3] * uStrideH + ky * uDilH - uPadH;
    bool ok0 = ix0 >= 0 && ix0 < uInW && iy0 >= 0 && iy0 < uInH;
    bool ok1 = ix1 >= 0 && ix1 < uInW && iy1 >= 0 && iy1 < uInH;
    bool ok2 = ix2 >= 0 && ix2 < uInW && iy2 >= 0 && iy2 < uInH;
    bool ok3 = ix3 >= 0 && ix3 < uInW && iy3 >= 0 && iy3 < uInH;
    int wrow = tap * uM + m0;
    for (int cg = 0; cg < uCG; ++cg) {
      vec4 x0 = ok0 ? fetchX(cg, ix0, iy0) : vec4(0.0);
      vec4 x1 = ok1 ? fetchX(cg, ix1, iy1) : vec4(0.0);
      vec4 x2 = ok2 ? fetchX(cg, ix2, iy2) : vec4(0.0);
      vec4 x3 = ok3 ? fetchX(cg, ix3, iy3) : vec4(0.0);
      vec4 c0 = vec4(x0.x, x1.x, x2.x, x3.x);
      vec4 c1 = vec4(x0.y, x1.y, x2.y, x3.y);
      vec4 c2 = vec4(x0.z, x1.z, x2.z, x3.z);
      vec4 c3 = vec4(x0.w, x1.w, x2.w, x3.w);
      vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, wrow), 0));
      vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 1), 0));
      vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 2), 0));
      vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, wrow + 3), 0));
      a0 += w0.x * c0 + w0.y * c1 + w0.z * c2 + w0.w * c3;
      a1 += w1.x * c0 + w1.y * c1 + w1.z * c2 + w1.w * c3;
      a2 += w2.x * c0 + w2.y * c1 + w2.z * c2 + w2.w * c3;
      a3 += w3.x * c0 + w3.y * c1 + w3.z * c2 + w3.w * c3;
    }
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;

// Linear (token-major NHWC4 atlas input): 4 output rows x 4 tokens per fragment.
const GEMM_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform int uCG;
uniform int uPixRows;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
vec4 fetchToken(int cg, int p) {
  int tx = p & 2047;
  int ty = p >> 11;
  return texelFetch(uInput, ivec2(tx, cg * uPixRows + ty), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int m0 = fc.y * 4;
  int n0 = ng * 4;
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int cg = 0; cg < uCG; ++cg) {
    vec4 x0 = fetchToken(cg, n0);
    vec4 x1 = fetchToken(cg, n0 + 1);
    vec4 x2 = fetchToken(cg, n0 + 2);
    vec4 x3 = fetchToken(cg, n0 + 3);
    vec4 c0 = vec4(x0.x, x1.x, x2.x, x3.x);
    vec4 c1 = vec4(x0.y, x1.y, x2.y, x3.y);
    vec4 c2 = vec4(x0.z, x1.z, x2.z, x3.z);
    vec4 c3 = vec4(x0.w, x1.w, x2.w, x3.w);
    vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, m0), 0));
    vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 1), 0));
    vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 2), 0));
    vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 3), 0));
    a0 += w0.x * c0 + w0.y * c1 + w0.z * c2 + w0.w * c3;
    a1 += w1.x * c0 + w1.y * c1 + w1.z * c2 + w1.w * c3;
    a2 += w2.x * c0 + w2.y * c1 + w2.z * c2 + w2.w * c3;
    a3 += w3.x * c0 + w3.y * c1 + w3.z * c2 + w3.w * c3;
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;

const PACK_LINEAR_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int og = fc.x;
  int tg = fc.y >> 2;
  int lane = fc.y & 3;
  vec4 a0 = texelFetch(uA0, ivec2(tg, og), 0);
  vec4 a1 = texelFetch(uA1, ivec2(tg, og), 0);
  vec4 a2 = texelFetch(uA2, ivec2(tg, og), 0);
  vec4 a3 = texelFetch(uA3, ivec2(tg, og), 0);
  o = vec4(pick(a0, lane), pick(a1, lane), pick(a2, lane), pick(a3, lane));
}`;

// Token-major GEMM input variant: input texture is [cols/4, tokens] RGBA32F
// holding 4 channels of one token per texel (the PACK_LINEAR layout).
const GEMM_TM_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp isampler2D;
precision highp sampler2D;
uniform isampler2D uWeights;
uniform sampler2D uInput;
uniform sampler2D uScaleBias;
uniform sampler2D uMask;
uniform int uCG;
uniform int uTokens;
uniform int uUseMask;
layout(location = 0) out vec4 o0;
layout(location = 1) out vec4 o1;
layout(location = 2) out vec4 o2;
layout(location = 3) out vec4 o3;
vec4 fetchToken(int cg, int p) {
  if (p >= uTokens) return vec4(0.0);
  return texelFetch(uInput, ivec2(cg, p), 0);
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int ng = fc.x;
  int m0 = fc.y * 4;
  int n0 = ng * 4;
  vec4 m = uUseMask == 1 ? texelFetch(uMask, ivec2(ng, 0), 0) : vec4(1.0);
  vec4 a0 = vec4(0.0);
  vec4 a1 = vec4(0.0);
  vec4 a2 = vec4(0.0);
  vec4 a3 = vec4(0.0);
  for (int cg = 0; cg < uCG; ++cg) {
    vec4 x0 = fetchToken(cg, n0) * m.x;
    vec4 x1 = fetchToken(cg, n0 + 1) * m.y;
    vec4 x2 = fetchToken(cg, n0 + 2) * m.z;
    vec4 x3 = fetchToken(cg, n0 + 3) * m.w;
    vec4 c0 = vec4(x0.x, x1.x, x2.x, x3.x);
    vec4 c1 = vec4(x0.y, x1.y, x2.y, x3.y);
    vec4 c2 = vec4(x0.z, x1.z, x2.z, x3.z);
    vec4 c3 = vec4(x0.w, x1.w, x2.w, x3.w);
    vec4 w0 = vec4(texelFetch(uWeights, ivec2(cg, m0), 0));
    vec4 w1 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 1), 0));
    vec4 w2 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 2), 0));
    vec4 w3 = vec4(texelFetch(uWeights, ivec2(cg, m0 + 3), 0));
    a0 += w0.x * c0 + w0.y * c1 + w0.z * c2 + w0.w * c3;
    a1 += w1.x * c0 + w1.y * c1 + w1.z * c2 + w1.w * c3;
    a2 += w2.x * c0 + w2.y * c1 + w2.z * c2 + w2.w * c3;
    a3 += w3.x * c0 + w3.y * c1 + w3.z * c2 + w3.w * c3;
  }
  vec2 sb0 = texelFetch(uScaleBias, ivec2(m0, 0), 0).rg;
  vec2 sb1 = texelFetch(uScaleBias, ivec2(m0 + 1, 0), 0).rg;
  vec2 sb2 = texelFetch(uScaleBias, ivec2(m0 + 2, 0), 0).rg;
  vec2 sb3 = texelFetch(uScaleBias, ivec2(m0 + 3, 0), 0).rg;
  o0 = a0 * sb0.x + sb0.y;
  o1 = a1 * sb1.x + sb1.y;
  o2 = a2 * sb2.x + sb2.y;
  o3 = a3 * sb3.x + sb3.y;
}`;

// Per-token LayerNorm statistics over token-major [CG, tokens] input:
// output texel t = (mean, 1/sqrt(var + eps), 0, 0).
const LN_STATS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uIn;
uniform int uCG;
uniform float uEps;
out vec4 o;
void main() {
  int t = int(gl_FragCoord.x);
  float sum = 0.0;
  for (int c = 0; c < uCG; ++c) {
    vec4 v = texelFetch(uIn, ivec2(c, t), 0);
    sum += v.x + v.y + v.z + v.w;
  }
  float dim = float(uCG) * 4.0;
  float mean = sum / dim;
  float acc = 0.0;
  for (int c = 0; c < uCG; ++c) {
    vec4 d = texelFetch(uIn, ivec2(c, t), 0) - mean;
    acc += dot(d, d);
  }
  float inv = inversesqrt(acc / dim + uEps);
  o = vec4(mean, inv, 0.0, 0.0);
}`;

// LayerNorm normalize pass: output token-major [CG, tokens].
// uParams rows: row 0 gamma, row 1 beta (each RGBA32F [CG, 2]).
const LN_NORM_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uIn;
uniform sampler2D uStats;
uniform sampler2D uParams;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  vec4 st = texelFetch(uStats, ivec2(fc.y, 0), 0);
  vec4 v = texelFetch(uIn, ivec2(fc.x, fc.y), 0);
  vec4 g = texelFetch(uParams, ivec2(fc.x, 0), 0);
  vec4 b = texelFetch(uParams, ivec2(fc.x, 1), 0);
  o = ((v - st.x) * st.y) * g + b;
}`;

// Per-token max over class rows of the 4 score-GEMM attachments.
// Output texel ng = scores of tokens 4ng..4ng+3.
const SCORE_MAX_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA0;
uniform sampler2D uA1;
uniform sampler2D uA2;
uniform sampler2D uA3;
uniform int uRows;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  vec4 m = vec4(-3.402823e38);
  for (int r = 0; r < uRows; ++r) {
    int ai = r & 3;
    int og = r >> 2;
    vec4 v = ai == 0 ? texelFetch(uA0, ivec2(fc.x, og), 0)
           : ai == 1 ? texelFetch(uA1, ivec2(fc.x, og), 0)
           : ai == 2 ? texelFetch(uA2, ivec2(fc.x, og), 0)
           : texelFetch(uA3, ivec2(fc.x, og), 0);
    m = max(m, v);
  }
  o = m;
}`;

// Gather token-major rows from a pinned [CG, tokens] texture.
// uIdx holds 4 row indices per RGBA32F texel. Output: [CG, count].
const GATHER_ROWS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uNorm;
uniform sampler2D uIdx;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  vec4 iv = texelFetch(uIdx, ivec2(fc.y >> 2, 0), 0);
  int lane = fc.y & 3;
  float idxf = lane == 0 ? iv.x : lane == 1 ? iv.y : lane == 2 ? iv.z : iv.w;
  int idx = int(idxf + 0.5);
  o = texelFetch(uNorm, ivec2(fc.x, idx), 0);
}`;

const S2R_CLOSURE_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uA;
uniform sampler2D uB;
uniform int uK4;
uniform int uMode;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  vec4 acc = vec4(0.0);
  for (int kg = 0; kg < uK4; ++kg) {
    vec4 a = texelFetch(uA, ivec2(kg, fc.y), 0);
    vec4 b0 = texelFetch(uB, ivec2(fc.x, kg * 4), 0);
    vec4 b1 = texelFetch(uB, ivec2(fc.x, kg * 4 + 1), 0);
    vec4 b2 = texelFetch(uB, ivec2(fc.x, kg * 4 + 2), 0);
    vec4 b3 = texelFetch(uB, ivec2(fc.x, kg * 4 + 3), 0);
    acc += a.x * b0 + a.y * b1 + a.z * b2 + a.w * b3;
  }
  if (uMode == 1) {
    vec4 arow = texelFetch(uA, ivec2(fc.x, fc.y), 0);
    vec4 brow = texelFetch(uB, ivec2(fc.x, fc.y), 0);
    o = arow + 0.5 * brow + 0.25 * acc;
  } else {
    o = acc;
  }
}`;

const COPY_ROWS_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uSrc;
uniform int uRowOffset;
out vec4 o;
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  o = texelFetch(uSrc, ivec2(fc.x, fc.y - uRowOffset), 0);
}`;

const UPSAMPLE2X_SRC = `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
uniform sampler2D uIn;
uniform int uInW;
uniform int uOutW;
out vec4 o;
float pick(vec4 v, int i) {
  if (i == 0) return v.x;
  if (i == 1) return v.y;
  if (i == 2) return v.z;
  return v.w;
}
void main() {
  ivec2 fc = ivec2(gl_FragCoord.xy);
  int base = fc.x * 4;
  float r0 = 0.0;
  float r1 = 0.0;
  float r2 = 0.0;
  float r3 = 0.0;
  for (int lane = 0; lane < 4; ++lane) {
    int so = base + lane;
    int oy = so / uOutW;
    int ox = so - oy * uOutW;
    int si = (oy >> 1) * uInW + (ox >> 1);
    int ng = si >> 2;
    int sl = si & 3;
    vec4 v = texelFetch(uIn, ivec2(ng, fc.y), 0);
    float val = pick(v, sl);
    if (lane == 0) r0 = val;
    else if (lane == 1) r1 = val;
    else if (lane == 2) r2 = val;
    else r3 = val;
  }
  o = vec4(r0, r1, r2, r3);
}`;

function createContext() {
  try {
    let canvas = null;
    if (typeof OffscreenCanvas !== 'undefined') {
      canvas = new OffscreenCanvas(1, 1);
    } else if (typeof document !== 'undefined') {
      canvas = document.createElement('canvas');
    }
    if (!canvas) return null;
    const gl = canvas.getContext('webgl2', {
      alpha: false,
      antialias: false,
      depth: false,
      stencil: false,
      premultipliedAlpha: false,
      preserveDrawingBuffer: false,
      powerPreference: 'high-performance',
    });
    return gl || null;
  } catch {
    return null;
  }
}

const uniformLocations = new WeakMap();

function uniformLocation(gl, program, name) {
  let map = uniformLocations.get(program);
  if (!map) {
    map = new Map();
    uniformLocations.set(program, map);
  }
  let loc = map.get(name);
  if (loc === undefined) {
    loc = gl.getUniformLocation(program, name);
    map.set(name, loc);
  }
  return loc;
}

function compile(gl, type, src) {
  const sh = gl.createShader(type);
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    const log = gl.getShaderInfoLog(sh);
    gl.deleteShader(sh);
    throw new Error(`webgl2 shader compile failed: ${log}`);
  }
  return sh;
}

function link(gl, vsSrc, fsSrc) {
  const vs = compile(gl, gl.VERTEX_SHADER, vsSrc);
  const fs = compile(gl, gl.FRAGMENT_SHADER, fsSrc);
  const prog = gl.createProgram();
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    const log = gl.getProgramInfoLog(prog);
    gl.deleteProgram(prog);
    throw new Error(`webgl2 program link failed: ${log}`);
  }
  return prog;
}

export function createWebGL2Backend(options = {}) {
  const firefox =
    typeof navigator !== 'undefined' && /Firefox\//.test(navigator.userAgent || '');
  const state = {
    memory: null,
    gl: null,
    fp32: false,
    texFmt: new WeakMap(),
    enabled: false,
    disabled: false,
    reason: 'not-initialized',
    maxTex: 0,
    weightCache: new Map(),
    conv: null,
    conv3: null,
    convGen: null,
    gemm: null,
    gemmTm: null,
    lnStats: null,
    lnNorm: null,
    scoreMax: null,
    gather: null,
    packLinear: null,
    pack: null,
    packSumSilu: null,
    matrixToAtlas: null,
    packSumAtlas: null,
    packSumAdd: null,
    packAtlasAct: null,
    convDw: null,
    packReluAdd: null,
    valueSample: null,
    valueProject: null,
    attProj: null,
    attScore: null,
    attSoftmax: null,
    attValue: null,
    pinned: new Map(),
    pinSeq: 0,
    vao: null,
    glInfo: null,
    stats: { calls: 0, ok: 0, fallback: 0, errors: 0, ms1: 0, ms3: 0, msL: 0, msG: 0, msB: 0, msP: 0, msC: 0, msH: 0, msD2: 0, msD: 0, msV: 0, msS: 0, msM: 0, msT: 0, msR: 0, msU: 0, ok1: 0, ok3: 0, okL: 0, okG: 0, okB: 0, okP: 0, okC: 0, okH: 0, okD2: 0, okD: 0, okV: 0, okS: 0, okM: 0, okT: 0, okR: 0, okU: 0 },
    lastError: null,
    texPool: new Map(),
    inputPool: new Map(),
    atlasPool: new Map(),
    tmpPool: new Map(),
    fb1: null,
    fb2: null,
    fboChecked: false,
  };

  function init() {
    if (state.gl || state.disabled) return state.enabled;
    if (options.webgl2 === false) {
      state.disabled = true;
      state.reason = 'disabled-by-option';
      return false;
    }
    const gl = createContext();
    if (!gl) {
      state.disabled = true;
      state.reason = 'no-webgl2';
      return false;
    }
    const colorFloat = gl.getExtension('EXT_color_buffer_float');
    if (!colorFloat) {
      state.disabled = true;
      state.reason = 'no-ext-color-buffer-float';
      return false;
    }
    const maxTex = gl.getParameter(gl.MAX_TEXTURE_SIZE);
    const maxDraw = gl.getParameter(gl.MAX_DRAW_BUFFERS);
    const maxAttach = gl.getParameter(gl.MAX_COLOR_ATTACHMENTS);
    if (maxDraw < 4 || maxAttach < 4) {
      state.disabled = true;
      state.reason = 'insufficient-mrt';
      return false;
    }
    try {
      const probeI = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, probeI);
      gl.texImage2D(
        gl.TEXTURE_2D,
        0,
        gl.RGBA8I,
        1,
        1,
        0,
        gl.RGBA_INTEGER,
        gl.BYTE,
        new Int8Array([1, -1, 2, -2]),
      );
      gl.deleteTexture(probeI);
      if (gl.getError() !== gl.NO_ERROR) throw new Error('RGBA8I texture unsupported');
      const conv = link(gl, VERT_SRC, CONV_SRC);
      const conv3 = link(gl, VERT_SRC, CONV3_SRC);
      const convGen = link(gl, VERT_SRC, CONV_GEN_SRC);
      const gemm = link(gl, VERT_SRC, GEMM_SRC);
      const pack = link(gl, VERT_SRC, PACK_SRC);
      const packSumSilu = link(gl, VERT_SRC, PACK_SUM_SILU_SRC);
      const matrixToAtlas = link(gl, VERT_SRC, MATRIX_TO_ATLAS_SRC);
      const packSumAtlas = link(gl, VERT_SRC, PACK_SUM_SILU_ATLAS_SRC);
      const packSumAdd = link(gl, VERT_SRC, PACK_SUM_SILU_ADD_SRC);
      const packAtlasAct = link(gl, VERT_SRC, PACK_ATLAS_ACT_OFFSET_SRC);
      const packAtlasTile = link(gl, VERT_SRC, PACK_ATLAS_TILE_SRC);
      const maxpoolAtlas = link(gl, VERT_SRC, MAXPOOL_ATLAS_SRC);
      const convDw = link(gl, VERT_SRC, CONV_DW_SRC);
      const packReluAdd = link(gl, VERT_SRC, PACK_RELU_ADD_SRC);
      const valueSample = link(gl, VERT_SRC, VALUE_SAMPLE_SRC);
      const valueProject = link(gl, VERT_SRC, VALUE_PROJECT_SRC);
      const attProj = link(gl, VERT_SRC, ATT_PROJ_SRC);
      const attScore = link(gl, VERT_SRC, ATT_SCORE_SRC);
      const attSoftmax = link(gl, VERT_SRC, ATT_SOFTMAX_SRC);
      const attValue = link(gl, VERT_SRC, ATT_VALUE_SRC);
      const packLinear = link(gl, VERT_SRC, PACK_LINEAR_SRC);
      const gemmTm = link(gl, VERT_SRC, GEMM_TM_SRC);
      const lnStats = link(gl, VERT_SRC, LN_STATS_SRC);
      const lnNorm = link(gl, VERT_SRC, LN_NORM_SRC);
      const scoreMax = link(gl, VERT_SRC, SCORE_MAX_SRC);
      const gather = link(gl, VERT_SRC, GATHER_ROWS_SRC);
      const s2rClosure = link(gl, VERT_SRC, S2R_CLOSURE_SRC);
      const copyRows = link(gl, VERT_SRC, COPY_ROWS_SRC);
      const upsample2x = link(gl, VERT_SRC, UPSAMPLE2X_SRC);
      gl.useProgram(conv);
      gl.uniform1i(uniformLocation(gl, conv, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, conv, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, conv, 'uScaleBias'), 2);
      gl.useProgram(conv3);
      gl.uniform1i(uniformLocation(gl, conv3, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, conv3, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, conv3, 'uScaleBias'), 2);
      gl.useProgram(convGen);
      gl.uniform1i(uniformLocation(gl, convGen, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, convGen, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, convGen, 'uScaleBias'), 2);
      gl.useProgram(gemm);
      gl.uniform1i(uniformLocation(gl, gemm, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, gemm, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, gemm, 'uScaleBias'), 2);
      gl.useProgram(packSumSilu);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packSumSilu, `uA${i}`), i);
        gl.uniform1i(uniformLocation(gl, packSumSilu, `uB${i}`), i + 4);
      }
      gl.useProgram(matrixToAtlas);
      gl.uniform1i(uniformLocation(gl, matrixToAtlas, 'uIn'), 0);
      gl.useProgram(packSumAtlas);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packSumAtlas, `uA${i}`), i);
        gl.uniform1i(uniformLocation(gl, packSumAtlas, `uB${i}`), i + 4);
      }
      gl.useProgram(packSumAdd);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packSumAdd, `uA${i}`), i);
        gl.uniform1i(uniformLocation(gl, packSumAdd, `uB${i}`), i + 4);
      }
      gl.uniform1i(uniformLocation(gl, packSumAdd, 'uAdd'), 8);
      gl.useProgram(packAtlasAct);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packAtlasAct, `uA${i}`), i);
      }
      gl.useProgram(packAtlasTile);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packAtlasTile, `uA${i}`), i);
      }
      gl.useProgram(maxpoolAtlas);
      gl.uniform1i(uniformLocation(gl, maxpoolAtlas, 'uIn'), 0);
      gl.useProgram(convDw);
      gl.uniform1i(uniformLocation(gl, convDw, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, convDw, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, convDw, 'uScaleBias'), 2);
      gl.useProgram(packReluAdd);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, packReluAdd, `uA${i}`), i);
      }
      gl.uniform1i(uniformLocation(gl, packReluAdd, 'uAdd'), 4);
      gl.useProgram(valueSample);
      gl.uniform1i(uniformLocation(gl, valueSample, 'uEnc'), 0);
      gl.uniform1i(uniformLocation(gl, valueSample, 'uRects'), 1);
      gl.uniform1i(uniformLocation(gl, valueSample, 'uOffsets'), 2);
      gl.uniform1i(uniformLocation(gl, valueSample, 'uWeights'), 3);
      gl.useProgram(valueProject);
      gl.uniform1i(uniformLocation(gl, valueProject, 'uS'), 0);
      gl.uniform1i(uniformLocation(gl, valueProject, 'uWeights'), 1);
      gl.uniform1i(uniformLocation(gl, valueProject, 'uScaleBias'), 2);
      gl.useProgram(attProj);
      gl.uniform1i(uniformLocation(gl, attProj, 'uIn'), 0);
      gl.uniform1i(uniformLocation(gl, attProj, 'uWeights'), 1);
      gl.uniform1i(uniformLocation(gl, attProj, 'uScaleBias'), 2);
      gl.useProgram(attScore);
      gl.uniform1i(uniformLocation(gl, attScore, 'uQ'), 0);
      gl.uniform1i(uniformLocation(gl, attScore, 'uK'), 1);
      gl.useProgram(attSoftmax);
      gl.uniform1i(uniformLocation(gl, attSoftmax, 'uScore'), 0);
      gl.useProgram(attValue);
      gl.uniform1i(uniformLocation(gl, attValue, 'uScore'), 0);
      gl.uniform1i(uniformLocation(gl, attValue, 'uStats'), 1);
      gl.uniform1i(uniformLocation(gl, attValue, 'uV'), 2);
      gl.useProgram(pack);
      gl.uniform1i(uniformLocation(gl, pack, 'uA0'), 0);
      gl.uniform1i(uniformLocation(gl, pack, 'uA1'), 1);
      gl.uniform1i(uniformLocation(gl, pack, 'uA2'), 2);
      gl.uniform1i(uniformLocation(gl, pack, 'uA3'), 3);
      gl.useProgram(packLinear);
      gl.uniform1i(uniformLocation(gl, packLinear, 'uA0'), 0);
      gl.uniform1i(uniformLocation(gl, packLinear, 'uA1'), 1);
      gl.uniform1i(uniformLocation(gl, packLinear, 'uA2'), 2);
      gl.uniform1i(uniformLocation(gl, packLinear, 'uA3'), 3);
      gl.useProgram(gemmTm);
      gl.uniform1i(uniformLocation(gl, gemmTm, 'uWeights'), 0);
      gl.uniform1i(uniformLocation(gl, gemmTm, 'uInput'), 1);
      gl.uniform1i(uniformLocation(gl, gemmTm, 'uScaleBias'), 2);
      gl.uniform1i(uniformLocation(gl, gemmTm, 'uMask'), 3);
      gl.useProgram(lnStats);
      gl.uniform1i(uniformLocation(gl, lnStats, 'uIn'), 0);
      gl.useProgram(lnNorm);
      gl.uniform1i(uniformLocation(gl, lnNorm, 'uIn'), 0);
      gl.uniform1i(uniformLocation(gl, lnNorm, 'uStats'), 1);
      gl.uniform1i(uniformLocation(gl, lnNorm, 'uParams'), 2);
      gl.useProgram(scoreMax);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(uniformLocation(gl, scoreMax, `uA${i}`), i);
      }
      gl.useProgram(gather);
      gl.uniform1i(uniformLocation(gl, gather, 'uNorm'), 0);
      gl.uniform1i(uniformLocation(gl, gather, 'uIdx'), 1);
      gl.useProgram(s2rClosure);
      gl.uniform1i(uniformLocation(gl, s2rClosure, 'uA'), 0);
      gl.uniform1i(uniformLocation(gl, s2rClosure, 'uB'), 1);
      gl.useProgram(copyRows);
      gl.uniform1i(uniformLocation(gl, copyRows, 'uSrc'), 0);
      gl.useProgram(upsample2x);
      gl.uniform1i(uniformLocation(gl, upsample2x, 'uIn'), 0);
      state.conv = conv;
      state.conv3 = conv3;
      state.convGen = convGen;
      state.gemm = gemm;
      state.pack = pack;
      state.packLinear = packLinear;
      state.packSumSilu = packSumSilu;
      state.matrixToAtlas = matrixToAtlas;
      state.packSumAtlas = packSumAtlas;
      state.packSumAdd = packSumAdd;
      state.packAtlasAct = packAtlasAct;
      state.packAtlasTile = packAtlasTile;
      state.maxpoolAtlas = maxpoolAtlas;
      state.convDw = convDw;
      state.packReluAdd = packReluAdd;
      state.valueSample = valueSample;
      state.valueProject = valueProject;
      state.attProj = attProj;
      state.attScore = attScore;
      state.attSoftmax = attSoftmax;
      state.attValue = attValue;
      state.gemmTm = gemmTm;
      state.lnStats = lnStats;
      state.lnNorm = lnNorm;
      state.scoreMax = scoreMax;
      state.gather = gather;
      state.s2rClosure = s2rClosure;
      state.copyRows = copyRows;
      state.upsample2x = upsample2x;
      state.vao = gl.createVertexArray();
      state.fb1 = gl.createFramebuffer();
      state.fb2 = gl.createFramebuffer();
      state.gl = gl;
      state.maxTex = maxTex;
      state.enabled = true;
      state.reason = 'ok';
      state.glInfo = {
        renderer: gl.getParameter(gl.RENDERER),
        vendor: gl.getParameter(gl.VENDOR),
        maxTeX: maxTex,
        maxDrawBuffers: maxDraw,
        maxColorAttachments: maxAttach,
      };
      return true;
    } catch (error) {
      state.disabled = true;
      state.reason = String(error && error.message ? error.message : error);
      return false;
    }
  }

  function makeTexture(gl, internalFormat, width, height, format, type, data) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(
      gl.TEXTURE_2D,
      0,
      internalFormat,
      width,
      height,
      0,
      format,
      type,
      data,
    );
    return tex;
  }

  function makeTarget(gl, width, height, fp32) {
    const tex = makeTexture(
      gl,
      fp32 ? gl.RGBA32F : gl.RGBA16F,
      width,
      height,
      gl.RGBA,
      gl.FLOAT,
      null,
    );
    state.texFmt.set(tex, fp32 === true);
    return tex;
  }

  function acquireTarget(w, h) {
    const gl = state.gl;
    const fp32 = state.fp32 === true;
    const key = `${fp32 ? 'f32' : 'f16'}:${w}x${h}`;
    let list = state.texPool.get(key);
    if (!list) {
      list = [];
      state.texPool.set(key, list);
    }
    if (list.length) return list.pop();
    return makeTarget(gl, w, h, fp32);
  }

  function releaseTarget(w, h, tex) {
    if (!tex) return;
    const fp32 = state.texFmt.get(tex) === true;
    const key = `${fp32 ? 'f32' : 'f16'}:${w}x${h}`;
    let list = state.texPool.get(key);
    if (!list) {
      list = [];
      state.texPool.set(key, list);
    }
    if (list.length < 12) {
      list.push(tex);
    } else {
      state.gl.deleteTexture(tex);
    }
  }

  function acquireInput(w, h, data) {
    const gl = state.gl;
    const fp32 = state.fp32 === true;
    const key = `${fp32 ? 'f32' : 'f16'}:${w}x${h}`;
    let list = state.inputPool.get(key);
    if (!list) {
      list = [];
      state.inputPool.set(key, list);
    }
    let tex = list.pop();
    if (!tex) {
      tex = makeTexture(
        gl,
        fp32 ? gl.RGBA32F : gl.RGBA16F,
        w,
        h,
        gl.RGBA,
        gl.FLOAT,
        data,
      );
      state.texFmt.set(tex, fp32);
      return tex;
    }
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.FLOAT, data);
    return tex;
  }

  function releaseInput(w, h, tex) {
    if (!tex) return;
    const fp32 = state.texFmt.get(tex) === true;
    const key = `${fp32 ? 'f32' : 'f16'}:${w}x${h}`;
    let list = state.inputPool.get(key);
    if (!list) {
      list = [];
      state.inputPool.set(key, list);
    }
    if (list.length < 12) {
      list.push(tex);
    } else {
      state.gl.deleteTexture(tex);
    }
  }

  function acquireTmp(length) {
    let buf = state.tmpPool.get(length);
    if (!buf) {
      buf = new Float32Array(length);
      state.tmpPool.set(length, buf);
    }
    return buf;
  }

  function getWeights(key, weightsPtr, scalesPtr, biasPtr, inC, outC) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const wData = new Int8Array(memory.buffer, weightsPtr, inC * outC);
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      inC / 4,
      outC,
      gl.RGBA_INTEGER,
      gl.BYTE,
      wData,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, outC);
    const bias = new Float32Array(memory.buffer, biasPtr, outC);
    const sb = new Float32Array(outC * 2);
    for (let i = 0; i < outC; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, outC, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }

  function getPaddedWeights(key, weightsPtr, scalesPtr, biasPtr, inC, outC) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const padInC = Math.ceil(inC / 4) * 4;
    const src = new Int8Array(memory.buffer, weightsPtr, inC * outC);
    const padded = new Int8Array(outC * padInC);
    for (let r = 0; r < outC; r += 1) {
      padded.set(src.subarray(r * inC, (r + 1) * inC), r * padInC);
    }
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      padInC / 4,
      outC,
      gl.RGBA_INTEGER,
      gl.BYTE,
      padded,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, outC);
    const bias = new Float32Array(memory.buffer, biasPtr, outC);
    const sb = new Float32Array(outC * 2);
    for (let i = 0; i < outC; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, outC, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }

  function getWeights3(key, weightsPtr, scalesPtr, biasPtr, inC, outC) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    let packed;
    if (state.exports && state.exports.tl_pack_w3) {
      const ptr = state.exports.tl_pack_w3(weightsPtr, outC, inC);
      packed = new Int8Array(memory.buffer, ptr, 9 * outC * inC);
    } else {
      const src = new Int8Array(memory.buffer, weightsPtr, inC * outC * 9);
      packed = new Int8Array(9 * outC * inC);
      const plane = outC * inC;
      for (let oc = 0; oc < outC; oc += 1) {
        const rowBase = oc * inC * 9;
        const dstRow = oc * inC;
        for (let ic = 0; ic < inC; ic += 1) {
          const s = rowBase + ic * 9;
          const d = dstRow + ic;
          for (let tap = 0; tap < 9; tap += 1) {
            packed[d + tap * plane] = src[s + tap];
          }
        }
      }
    }
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      inC / 4,
      9 * outC,
      gl.RGBA_INTEGER,
      gl.BYTE,
      packed,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, outC);
    const bias = new Float32Array(memory.buffer, biasPtr, outC);
    const sb = new Float32Array(outC * 2);
    for (let i = 0; i < outC; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, outC, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }


  function getWeightsDepthwise(key, weightsPtr, scalesPtr, biasPtr, channels, kh, kw) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const taps = kh * kw;
    let packed;
    if (state.exports && state.exports.tl_pack_wdw) {
      const ptr = state.exports.tl_pack_wdw(weightsPtr, channels, taps);
      packed = new Int8Array(memory.buffer, ptr, channels * taps);
    } else {
      const src = new Int8Array(memory.buffer, weightsPtr, channels * taps);
      packed = new Int8Array(channels * taps);
      const cgCount = channels / 4;
      for (let oc = 0; oc < channels; oc += 1) {
        const cg = oc >> 2;
        const r = oc & 3;
        const row = oc * taps;
        for (let tap = 0; tap < taps; tap += 1) {
          packed[(tap * cgCount + cg) * 4 + r] = src[row + tap];
        }
      }
    }
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      channels / 4,
      taps,
      gl.RGBA_INTEGER,
      gl.BYTE,
      packed,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, channels);
    const bias = new Float32Array(memory.buffer, biasPtr, channels);
    const sb = new Float32Array(channels * 2);
    for (let i = 0; i < channels; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, channels, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }

  function getWeightsGen(key, weightsPtr, scalesPtr, biasPtr, inC, outC, kh, kw) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const taps = kh * kw;
    const inC4 = (inC + 3) & ~3;
    const outC4 = (outC + 3) & ~3;
    let data;
    if (taps === 1 && inC === inC4 && outC === outC4) {
      data = new Int8Array(memory.buffer, weightsPtr, outC * inC);
    } else if (state.exports && state.exports.tl_pack_wgen) {
      const ptr = state.exports.tl_pack_wgen(
        weightsPtr,
        outC,
        inC,
        taps,
        outC4,
        inC4,
      );
      data = new Int8Array(memory.buffer, ptr, taps * outC4 * inC4);
    } else {
      const src = new Int8Array(memory.buffer, weightsPtr, outC * inC * taps);
      const packed = new Int8Array(taps * outC4 * inC4);
      for (let oc = 0; oc < outC; oc += 1) {
        const rowBase = oc * inC * taps;
        for (let ic = 0; ic < inC; ic += 1) {
          const tapBase = rowBase + ic * taps;
          for (let tap = 0; tap < taps; tap += 1) {
            packed[(tap * outC4 + oc) * inC4 + ic] = src[tapBase + tap];
          }
        }
      }
      data = packed;
    }
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      inC4 / 4,
      taps * outC4,
      gl.RGBA_INTEGER,
      gl.BYTE,
      data,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, outC);
    const bias = new Float32Array(memory.buffer, biasPtr, outC);
    const sb = new Float32Array(outC4 * 2);
    for (let i = 0; i < outC; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, outC4, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }

  function runStems(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 20);
    const inputPtr = P[0];
    const size = P[1];
    const outPtr = P[2];
    const hold = P[18] !== 0;
    const handleOutPtr = P[19];
    if (size < 8 || size % 4 !== 0 || !state.exports || !state.exports.tl_pack_atlas_nchw) {
      state.stats.fallback += 1;
      return 0;
    }
    const maxTex = state.maxTex;
    if (maxTex < 2048 || (maxTex & (maxTex - 1)) !== 0) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-stems maxTex=${maxTex}`;
      return 0;
    }
    const gl = state.gl;
    const pixW = 2048;
    const h1 = size >> 1;
    const h3 = h1 >> 1;
    const inS = size * size;
    const S1 = h1 * h1;
    const S3 = h3 * h3;
    const pixRowsIn = Math.ceil(inS / pixW);
    const pixRows1 = Math.ceil(S1 / pixW);
    const pixRows3 = Math.ceil(S3 / pixW);
    const outC = 48;
    const tilePix = maxTex * 4;
    const tileRows = tilePix / pixW;
    if (
      pixRows1 * 16 > maxTex ||
      pixRows3 * 8 > maxTex ||
      tileRows < 1 ||
      tileRows * pixW !== tilePix ||
      9 * 32 > maxTex ||
      4 * 16 > maxTex ||
      4 * 32 > maxTex ||
      5 * 48 > maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-stems atlas=${pixRows1 * 16}`;
      return 0;
    }
    let inputTex = null;
    let atlasS1 = null;
    let atlasS2a = null;
    let atlasEmb = null;
    let atlasS3 = null;
    try {
      const w1 = getWeightsGen(
        `kg:${P[3]}:${P[4]}:${P[5]}:3:32:3:3`,
        P[3],
        P[4],
        P[5],
        3,
        32,
        3,
        3,
      );
      const w2a = getWeightsGen(
        `kg:${P[6]}:${P[7]}:${P[8]}:32:16:2:2`,
        P[6],
        P[7],
        P[8],
        32,
        16,
        2,
        2,
      );
      const w2b = getWeightsGen(
        `kg:${P[9]}:${P[10]}:${P[11]}:16:32:2:2`,
        P[9],
        P[10],
        P[11],
        16,
        32,
        2,
        2,
      );
      const w3 = getWeightsGen(
        `kg:${P[12]}:${P[13]}:${P[14]}:64:32:3:3`,
        P[12],
        P[13],
        P[14],
        64,
        32,
        3,
        3,
      );
      const w4 = getWeightsGen(
        `kg:${P[15]}:${P[16]}:${P[17]}:32:48:1:1`,
        P[15],
        P[16],
        P[17],
        32,
        48,
        1,
        1,
      );
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      function bindFb1(att) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-stems-a');
          }
          state.fboChecked = true;
        }
      }
      function bindFb2(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-stems-b');
          }
          state.fboChecked = true;
        }
      }
      function convToAtlas(
        inTex,
        inC,
        inH,
        inW,
        inPixRows,
        src,
        outH,
        outW,
        outCVal,
        kh,
        kw,
        stride,
        pad,
        destAtlas,
        destPixRows,
        destCGOffset,
        act,
      ) {
        const inCG = Math.ceil(inC / 4);
        const outC4 = (outCVal + 3) & ~3;
        const outCG = outC4 / 4;
        const outPix = outH * outW;
        const rowPadded = Math.ceil(outPix / pixW) * pixW;
        gl.useProgram(state.convGen);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), outW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), stride);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), stride);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), pad);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), pad);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), kh * kw);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), kw);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), inCG);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), outC4);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), inPixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
        for (let start = 0; start < rowPadded; start += tilePix) {
          const paddedThis = Math.min(tilePix, rowPadded - start);
          const wNtile = paddedThis / 4;
          const att = [
            acquireTarget(wNtile, outCG),
            acquireTarget(wNtile, outCG),
            acquireTarget(wNtile, outCG),
            acquireTarget(wNtile, outCG),
          ];
          bindFb1(att);
          gl.useProgram(state.convGen);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, src.wTex);
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_2D, inTex);
          gl.activeTexture(gl.TEXTURE2);
          gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
          gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), start);
          gl.viewport(0, 0, wNtile, outCG);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
          bindFb2(destAtlas);
          gl.useProgram(state.packAtlasTile);
          gl.uniform1i(uniformLocation(gl, state.packAtlasTile, 'uPixRows'), destPixRows);
          const startRow = start / pixW;
          const rowsThis = Math.min(tileRows, destPixRows - startRow);
          gl.uniform1i(
            uniformLocation(gl, state.packAtlasTile, 'uRowStart'),
            startRow,
          );
          gl.uniform1i(
            uniformLocation(gl, state.packAtlasTile, 'uCGOffset'),
            destCGOffset,
          );
          gl.uniform1i(uniformLocation(gl, state.packAtlasTile, 'uAct'), act);
          gl.uniform1i(
            uniformLocation(gl, state.packAtlasTile, 'uRowsThis'),
            rowsThis,
          );
          for (let i = 0; i < 4; i += 1) {
            gl.activeTexture(gl.TEXTURE0 + i);
            gl.bindTexture(gl.TEXTURE_2D, att[i]);
          }
          gl.viewport(
            0,
            destCGOffset * destPixRows + startRow,
            pixW,
            (outCG - 1) * destPixRows + rowsThis,
          );
          gl.drawArrays(gl.TRIANGLES, 0, 3);
          for (const tex of att) releaseTarget(wNtile, outCG, tex);
          gl.useProgram(state.convGen);
        }
      }

      const inputPtrAtlas = state.exports.tl_pack_atlas_nchw(
        inputPtr,
        3,
        inS,
        pixW,
        pixRowsIn,
        1,
      );
      if (!inputPtrAtlas) throw new Error('stems-input-pack-failed');
      const inputView = new Float32Array(
        state.memory.buffer,
        inputPtrAtlas,
        pixW * pixRowsIn * 4,
      );
      inputTex = acquireInput(pixW, pixRowsIn, inputView);
      atlasS1 = acquireTarget(pixW, pixRows1 * 8);
      atlasS2a = acquireTarget(pixW, pixRows1 * 4);
      atlasEmb = acquireTarget(pixW, pixRows1 * 16);
      atlasS3 = acquireTarget(pixW, pixRows3 * 8);

      convToAtlas(
        inputTex,
        3,
        size,
        size,
        pixRowsIn,
        w1,
        h1,
        h1,
        32,
        3,
        3,
        2,
        1,
        atlasS1,
        pixRows1,
        0,
        1,
      );
      convToAtlas(
        atlasS1,
        32,
        h1,
        h1,
        pixRows1,
        w2a,
        h1,
        h1,
        16,
        2,
        2,
        1,
        0,
        atlasS2a,
        pixRows1,
        0,
        1,
      );
      convToAtlas(
        atlasS2a,
        16,
        h1,
        h1,
        pixRows1,
        w2b,
        h1,
        h1,
        32,
        2,
        2,
        1,
        0,
        atlasEmb,
        pixRows1,
        8,
        1,
      );

      bindFb2(atlasEmb);
      gl.useProgram(state.maxpoolAtlas);
      gl.uniform1i(uniformLocation(gl, state.maxpoolAtlas, 'uPixRows'), pixRows1);
      gl.uniform1i(uniformLocation(gl, state.maxpoolAtlas, 'uInW'), h1);
      gl.uniform1i(uniformLocation(gl, state.maxpoolAtlas, 'uInH'), h1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, atlasS1);
      gl.viewport(0, 0, pixW, pixRows1 * 8);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      convToAtlas(
        atlasEmb,
        64,
        h1,
        h1,
        pixRows1,
        w3,
        h3,
        h3,
        32,
        3,
        3,
        2,
        1,
        atlasS3,
        pixRows3,
        0,
        1,
      );

      gl.useProgram(state.convGen);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), h3);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), h3);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), h3);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), 8);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), 48);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows3);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, w4.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, atlasS3);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, w4.sbTex);

      const canHold = hold && handleOutPtr !== 0 && S3 <= tilePix && S3 % 4 === 0;
      const outView = canHold ? null : new Float32Array(state.memory.buffer, outPtr, outC * S3);
      for (let start = 0; start < S3; start += tilePix) {
        const tileReal = Math.min(tilePix, S3 - start);
        const wN = Math.ceil(tileReal / 4);
        const padded = wN * 4;
        const att = [
          acquireTarget(wN, 12),
          acquireTarget(wN, 12),
          acquireTarget(wN, 12),
          acquireTarget(wN, 12),
        ];
        bindFb1(att);
        gl.useProgram(state.convGen);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, w4.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, atlasS3);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, w4.sbTex);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), start);
        gl.viewport(0, 0, wN, 12);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const outTex = acquireTarget(wN, outC);
        bindFb2(outTex);
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 1);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, att[i]);
        }
        gl.viewport(0, 0, wN, outC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        if (canHold) {
          const handle = state.pinSeq + 1;
          state.pinSeq = handle;
          state.pinned.set(handle, {
            tex: outTex,
            tokens: outC,
            cols: wN,
            matrixW: wN,
            matrixC: outC,
          });
          new Int32Array(state.memory.buffer, handleOutPtr, 1)[0] = handle;
        } else if (start === 0 && padded === S3) {
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
        } else {
          const tmp = acquireTmp(outC * padded);
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
          for (let oc = 0; oc < outC; oc += 1) {
            outView.set(
              tmp.subarray(oc * padded, oc * padded + tileReal),
              oc * S3 + start,
            );
          }
        }
        if (!canHold) releaseTarget(wN, outC, outTex);
        for (const tex of att) releaseTarget(wN, 12, tex);
      }
      state.stats.ok += 1;
      state.stats.okT += 1;
      state.stats.msT += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, pixRowsIn, inputTex);
      if (atlasS1) releaseTarget(pixW, pixRows1 * 8, atlasS1);
      if (atlasS2a) releaseTarget(pixW, pixRows1 * 4, atlasS2a);
      if (atlasEmb) releaseTarget(pixW, pixRows1 * 16, atlasEmb);
      if (atlasS3) releaseTarget(pixW, pixRows3 * 8, atlasS3);
    }
  }

  function runConvGen(
    inputPtr,
    inC,
    inH,
    inW,
    weightsPtr,
    scalesPtr,
    biasPtr,
    outC,
    kh,
    kw,
    strideH,
    strideW,
    padH,
    padW,
    dilH,
    dilW,
    outH,
    outW,
    outPtr,
    act,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const inPix = inH * inW;
    const outPix = outH * outW;
    if (inC <= 0 || outC <= 0 || inPix <= 0 || outPix <= 0 || kh <= 0 || kw <= 0) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const fp32Input = (act & 16) !== 0;
    const actVal = act & 15;
    const inC4 = (inC + 3) & ~3;
    const outC4 = (outC + 3) & ~3;
    const inCG = inC4 / 4;
    const taps = kh * kw;
    const pixW = 2048;
    const pixRows = Math.ceil(inPix / pixW);
    const atlasH = pixRows * inCG;
    if (outC4 > state.maxTex || atlasH > state.maxTex || taps * outC4 > state.maxTex) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-gen atlasH=${atlasH} outC=${outC4}`;
      return 0;
    }
    const key = `kg:${weightsPtr}:${scalesPtr}:${biasPtr}:${inC}:${outC}:${kh}:${kw}`;
    let inputTex = null;
    let att = null;
    let outTex = null;
    let fb1 = null;
    let fb2 = null;
    let tileW = 0;
    let tileOG = 0;
    const prevFp32 = state.fp32;
    if (fp32Input) state.fp32 = true;
    try {
      const source = getWeightsGen(key, weightsPtr, scalesPtr, biasPtr, inC, outC, kh, kw);
      const atlasLen = pixW * atlasH * 4;
      let atlas;
      const atlasPtr =
        state.exports && state.exports.tl_pack_atlas_nchw
          ? state.exports.tl_pack_atlas_nchw(inputPtr, inC, inPix, pixW, pixRows, inCG)
          : 0;
      if (atlasPtr) {
        atlas = new Float32Array(state.memory.buffer, atlasPtr, atlasLen);
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
        atlas = state.atlasPool.get(atlasLen);
        if (!atlas) {
          atlas = new Float32Array(atlasLen);
          state.atlasPool.set(atlasLen, atlas);
        }
        for (let cg = 0; cg < inCG; cg += 1) {
          const c0 = cg * 4;
          const base = cg * pixRows * pixW * 4;
          if (c0 + 3 < inC) {
            const p0 = c0 * inPix;
            const p1 = p0 + inPix;
            const p2 = p1 + inPix;
            const p3 = p2 + inPix;
            for (let p = 0; p < inPix; p += 1) {
              const o = base + p * 4;
              atlas[o] = inputView[p0 + p];
              atlas[o + 1] = inputView[p1 + p];
              atlas[o + 2] = inputView[p2 + p];
              atlas[o + 3] = inputView[p3 + p];
            }
          } else {
            for (let p = 0; p < inPix; p += 1) {
              const o = base + p * 4;
              atlas[o] = c0 < inC ? inputView[c0 * inPix + p] : 0;
              atlas[o + 1] = c0 + 1 < inC ? inputView[(c0 + 1) * inPix + p] : 0;
              atlas[o + 2] = c0 + 2 < inC ? inputView[(c0 + 2) * inPix + p] : 0;
              atlas[o + 3] = c0 + 3 < inC ? inputView[(c0 + 3) * inPix + p] : 0;
            }
          }
        }
      }
      inputTex = acquireInput(pixW, atlasH, atlas);
      const outView = new Float32Array(state.memory.buffer, outPtr, outC * outPix);
      const tilePix = state.maxTex * 4;
      for (let start = 0; start < outPix; start += tilePix) {
        const remaining = outPix - start;
        const tileReal = Math.min(tilePix, remaining);
        const wNtile = Math.ceil(tileReal / 4);
        const tilePadded = wNtile * 4;
        tileW = wNtile;
        tileOG = outC4 / 4;
        att = [
          acquireTarget(wNtile, outC4 / 4),
          acquireTarget(wNtile, outC4 / 4),
          acquireTarget(wNtile, outC4 / 4),
          acquireTarget(wNtile, outC4 / 4),
        ];
        outTex = acquireTarget(wNtile, outC4);
        fb1 = state.fb1;
        gl.bindFramebuffer(gl.FRAMEBUFFER, fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          state.stats.fallback += 1;
          state.lastError = 'framebuffer-incomplete-gen-a';
          return 0;
        }
        gl.disable(gl.BLEND);
        gl.disable(gl.DEPTH_TEST);
        gl.disable(gl.SCISSOR_TEST);
        gl.disable(gl.CULL_FACE);
        gl.colorMask(true, true, true, true);
        gl.useProgram(state.convGen);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), outW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), start);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), strideH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), strideW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), padH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), padW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), dilH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), dilW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), taps);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), kw);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), inCG);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), outC4);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, source.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, inputTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
        gl.bindVertexArray(state.vao);
        gl.viewport(0, 0, wNtile, outC4 / 4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        fb2 = state.fb2;
        gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          outTex,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          state.stats.fallback += 1;
          state.lastError = 'framebuffer-incomplete-gen-b';
          return 0;
        }
        state.fboChecked = true;
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), actVal || 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, att[0]);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, att[1]);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, att[2]);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, att[3]);
        gl.viewport(0, 0, wNtile, outC4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (start === 0 && tilePadded === outPix && outC4 === outC) {
          gl.readPixels(0, 0, wNtile, outC, gl.RGBA, gl.FLOAT, outView);
        } else {
          const tmp = acquireTmp(outC4 * tilePadded);
          gl.readPixels(0, 0, wNtile, outC4, gl.RGBA, gl.FLOAT, tmp);
          for (let oc = 0; oc < outC; oc += 1) {
            outView.set(
              tmp.subarray(oc * tilePadded, oc * tilePadded + tileReal),
              oc * outPix + start,
            );
          }
        }
        for (const tex of att) releaseTarget(wNtile, outC4 / 4, tex);
        releaseTarget(wNtile, outC4, outTex);
        att = null;
        outTex = null;
      }
      state.stats.ok += 1;
      state.stats.okG += 1;
      state.stats.msG += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, atlasH, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(tileW, tileOG, tex);
      }
      if (outTex) releaseTarget(tileW, outC4, outTex);
    }
  }


  function runBottleneck(
    inputPtr,
    inC,
    inH,
    inW,
    w3Ptr,
    s3Ptr,
    b3Ptr,
    w1Ptr,
    s1Ptr,
    b1Ptr,
    outC,
    outPtr,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const inPix = inH * inW;
    const outPix = inPix;
    if (inC % 4 !== 0 || outC % 4 !== 0 || inC <= 0 || outC <= 0 || inPix <= 0) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const inCG = inC / 4;
    const pixW = 2048;
    const pixRows = Math.ceil(inPix / pixW);
    const atlasH = pixRows * inCG;
    const wN = Math.ceil(outPix / 4);
    const outPadded = wN * 4;
    if (
      wN > state.maxTex ||
      outC > state.maxTex ||
      atlasH > state.maxTex ||
      9 * outC > state.maxTex ||
      outC > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-b atlasH=${atlasH} wN=${wN}`;
      return 0;
    }
    const k3 = `k3:${w3Ptr}:${s3Ptr}:${b3Ptr}:${inC}:${outC}`;
    const k1 = `kg:${w1Ptr}:${s1Ptr}:${b1Ptr}:${inC}:${outC}:1:1`;
    let inputTex = null;
    let attA = null;
    let attB = null;
    let outTex = null;
    try {
      const src3 = getWeights3(k3, w3Ptr, s3Ptr, b3Ptr, inC, outC);
      const src1 = getWeightsGen(k1, w1Ptr, s1Ptr, b1Ptr, inC, outC, 1, 1);
      const atlasLen = pixW * atlasH * 4;
      let atlas;
      const atlasPtr =
        state.exports && state.exports.tl_pack_atlas_nchw
          ? state.exports.tl_pack_atlas_nchw(inputPtr, inC, inPix, pixW, pixRows, inCG)
          : 0;
      if (atlasPtr) {
        atlas = new Float32Array(state.memory.buffer, atlasPtr, atlasLen);
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
        atlas = state.atlasPool.get(atlasLen);
        if (!atlas) {
          atlas = new Float32Array(atlasLen);
          state.atlasPool.set(atlasLen, atlas);
        }
        for (let cg = 0; cg < inCG; cg += 1) {
          const c0 = cg * 4 * inPix;
          const c1 = c0 + inPix;
          const c2 = c1 + inPix;
          const c3 = c2 + inPix;
          const base = cg * pixRows * pixW * 4;
          for (let p = 0; p < inPix; p += 1) {
            const o = base + p * 4;
            atlas[o] = inputView[c0 + p];
            atlas[o + 1] = inputView[c1 + p];
            atlas[o + 2] = inputView[c2 + p];
            atlas[o + 3] = inputView[c3 + p];
          }
        }
      }
      inputTex = acquireInput(pixW, atlasH, atlas);
      attA = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      attB = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      outTex = acquireTarget(wN, outC);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.useProgram(state.conv3);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uOutW'), inW);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uStride'), 1);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uM'), outC);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCGOffset'), 0);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          attA[i],
          0,
        );
      }
      gl.drawBuffers([
        gl.COLOR_ATTACHMENT0,
        gl.COLOR_ATTACHMENT1,
        gl.COLOR_ATTACHMENT2,
        gl.COLOR_ATTACHMENT3,
      ]);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-b-a';
        return 0;
      }
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, src3.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, src3.sbTex);
      gl.bindVertexArray(state.vao);
      gl.viewport(0, 0, wN, outC / 4);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          attB[i],
          0,
        );
      }
      gl.useProgram(state.convGen);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), outC);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, src1.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, src1.sbTex);
      gl.viewport(0, 0, wN, outC / 4);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-b-b';
        return 0;
      }
      state.fboChecked = true;
      gl.useProgram(state.packSumSilu);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, attA[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, attA[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, attA[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, attA[3]);
      gl.activeTexture(gl.TEXTURE4);
      gl.bindTexture(gl.TEXTURE_2D, attB[0]);
      gl.activeTexture(gl.TEXTURE5);
      gl.bindTexture(gl.TEXTURE_2D, attB[1]);
      gl.activeTexture(gl.TEXTURE6);
      gl.bindTexture(gl.TEXTURE_2D, attB[2]);
      gl.activeTexture(gl.TEXTURE7);
      gl.bindTexture(gl.TEXTURE_2D, attB[3]);
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outView = new Float32Array(state.memory.buffer, outPtr, outC * outPix);
      if (outPadded === outPix) {
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
      } else {
        const tmp = acquireTmp(outC * outPadded);
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
        for (let oc = 0; oc < outC; oc += 1) {
          outView.set(tmp.subarray(oc * outPadded, oc * outPadded + outPix), oc * outPix);
        }
      }
      state.stats.ok += 1;
      state.stats.okB += 1;
      state.stats.msB += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, atlasH, inputTex);
      if (attA) {
        for (const tex of attA) releaseTarget(wN, outC / 4, tex);
      }
      if (attB) {
        for (const tex of attB) releaseTarget(wN, outC / 4, tex);
      }
      if (outTex) releaseTarget(wN, outC, outTex);
    }
  }






  function pinEncoderMatrix(inputPtr, tokens, cols) {
    if (!state.enabled && !init()) return 0;
    if (!state.memory) return 0;
    if (tokens <= 0 || cols <= 0 || cols % 4 !== 0) return 0;
    if (cols / 4 > state.maxTex || tokens > state.maxTex) return 0;
    try {
      const view = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
      const tex = makeTexture(
        state.gl,
        state.gl.RGBA32F,
        cols / 4,
        tokens,
        state.gl.RGBA,
        state.gl.FLOAT,
        view,
      );
      const handle = state.pinSeq + 1;
      state.pinSeq = handle;
      state.pinned.set(handle, { tex, tokens, cols });
      return handle;
    } catch (error) {
      return 0;
    }
  }

  function unpinEncoderMatrix(handle) {
    const entry = state.pinned.get(handle);
    if (!entry) return;
    if (state.gl && entry.tex) {
      if (entry.pool) {
        releaseTarget(entry.pool[0], entry.pool[1], entry.tex);
      } else {
        state.gl.deleteTexture(entry.tex);
      }
    }
    state.pinned.delete(handle);
  }

  function getWeightsPadded(key, weightsPtr, scalesPtr, biasPtr, inC, outC) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const rowsPad = (outC + 3) & ~3;
    const src = new Int8Array(memory.buffer, weightsPtr, inC * outC);
    const wData = new Int8Array(rowsPad * inC);
    wData.set(src);
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      inC / 4,
      rowsPad,
      gl.RGBA_INTEGER,
      gl.BYTE,
      wData,
    );
    const scales = new Float32Array(memory.buffer, scalesPtr, outC);
    const bias = new Float32Array(memory.buffer, biasPtr, outC);
    const sb = new Float32Array(rowsPad * 2);
    for (let i = 0; i < outC; i += 1) {
      sb[i * 2] = scales[i];
      sb[i * 2 + 1] = bias[i];
    }
    const sbTex = makeTexture(gl, gl.RG32F, rowsPad, 1, gl.RG, gl.FLOAT, sb);
    entry = { wTex, sbTex };
    state.weightCache.set(key, entry);
    return entry;
  }



  function runDepthwise(
    inputPtr,
    channels,
    inH,
    inW,
    weightsPtr,
    scalesPtr,
    biasPtr,
    outC,
    kh,
    kw,
    strideH,
    strideW,
    padH,
    padW,
    dilH,
    dilW,
    outH,
    outW,
    outPtr,
    act,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const inPix = inH * inW;
    const outPix = outH * outW;
    if (
      channels <= 0 ||
      outC !== channels ||
      channels % 4 !== 0 ||
      inPix <= 0 ||
      outPix <= 0 ||
      kh <= 0 ||
      kw <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const inCG = channels / 4;
    const taps = kh * kw;
    const pixW = 2048;
    const pixRows = Math.ceil(inPix / pixW);
    const atlasH = pixRows * inCG;
    const wN = Math.ceil(outPix / 4);
    const outPadded = wN * 4;
    if (
      wN > state.maxTex ||
      outC > state.maxTex ||
      atlasH > state.maxTex ||
      taps > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-dw atlasH=${atlasH} wN=${wN}`;
      return 0;
    }
    const key = `kdw:${weightsPtr}:${scalesPtr}:${biasPtr}:${channels}:${kh}:${kw}`;
    let inputTex = null;
    let att = null;
    let outTex = null;
    try {
      const source = getWeightsDepthwise(key, weightsPtr, scalesPtr, biasPtr, channels, kh, kw);
      const atlasLen = pixW * atlasH * 4;
      let atlas;
      const atlasPtr =
        state.exports && state.exports.tl_pack_atlas_nchw
          ? state.exports.tl_pack_atlas_nchw(
              inputPtr,
              channels,
              inPix,
              pixW,
              pixRows,
              inCG,
            )
          : 0;
      if (atlasPtr) {
        atlas = new Float32Array(state.memory.buffer, atlasPtr, atlasLen);
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, channels * inPix);
        atlas = state.atlasPool.get(atlasLen);
        if (!atlas) {
          atlas = new Float32Array(atlasLen);
          state.atlasPool.set(atlasLen, atlas);
        }
        for (let cg = 0; cg < inCG; cg += 1) {
          const c0 = cg * 4 * inPix;
          const c1 = c0 + inPix;
          const c2 = c1 + inPix;
          const c3 = c2 + inPix;
          const base = cg * pixRows * pixW * 4;
          for (let p = 0; p < inPix; p += 1) {
            const o = base + p * 4;
            atlas[o] = inputView[c0 + p];
            atlas[o + 1] = inputView[c1 + p];
            atlas[o + 2] = inputView[c2 + p];
            atlas[o + 3] = inputView[c3 + p];
          }
        }
      }
      inputTex = acquireInput(pixW, atlasH, atlas);
      att = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      outTex = acquireTarget(wN, outC);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          att[i],
          0,
        );
      }
      gl.drawBuffers([
        gl.COLOR_ATTACHMENT0,
        gl.COLOR_ATTACHMENT1,
        gl.COLOR_ATTACHMENT2,
        gl.COLOR_ATTACHMENT3,
      ]);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-dw-a';
        return 0;
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.useProgram(state.convDw);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uOutW'), outW);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideH'), strideH);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideW'), strideW);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadH'), padH);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadW'), padW);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilH'), dilH);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilW'), dilW);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uTaps'), taps);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uKw'), kw);
      gl.uniform1i(uniformLocation(gl, state.convDw, 'uPixRows'), pixRows);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, source.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
      gl.bindVertexArray(state.vao);
      gl.viewport(0, 0, wN, outC / 4);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-dw-b';
        return 0;
      }
      state.fboChecked = true;
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), act || 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, att[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, att[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, att[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, att[3]);
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outView = new Float32Array(state.memory.buffer, outPtr, outC * outPix);
      if (outPadded === outPix) {
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
      } else {
        const tmp = acquireTmp(outC * outPadded);
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
        for (let oc = 0; oc < outC; oc += 1) {
          outView.set(tmp.subarray(oc * outPadded, oc * outPadded + outPix), oc * outPix);
        }
      }
      state.stats.ok += 1;
      state.stats.okD += 1;
      state.stats.msD += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, atlasH, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(wN, outC / 4, tex);
      }
      if (outTex) releaseTarget(wN, outC, outTex);
    }
  }

  function runSelfAttention(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 17);
    const qkPtr = P[0];
    const vPtr = P[1];
    const tokens = P[2];
    const dim = P[3];
    const outPtr = P[16];
    if (tokens <= 0 || dim !== 256) {
      state.stats.fallback += 1;
      return 0;
    }
    const keyGroups = Math.ceil(tokens / 4);
    const rowCount = tokens * 8;
    if (
      state.maxTex < 2048 ||
      tokens > state.maxTex ||
      keyGroups > state.maxTex ||
      rowCount > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-att tokens=${tokens}`;
      return 0;
    }
    const gl = state.gl;
    const qw = P[4];
    const qs = P[5];
    const qb = P[6];
    const kw = P[7];
    const ks = P[8];
    const kb = P[9];
    const vw = P[10];
    const vs = P[11];
    const vb = P[12];
    const ow = P[13];
    const os = P[14];
    const ob = P[15];
    let qkTex = null;
    let vTex = null;
    let qTex = null;
    let kTex = null;
    let vProj = null;
    let ctxTex = null;
    let outTex = null;
    let scoreTex = null;
    let statsTex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      const srcQ = getWeights(`${qw}:${qs}:${qb}:${dim}:${dim}`, qw, qs, qb, dim, dim);
      const srcK = getWeights(`${kw}:${ks}:${kb}:${dim}:${dim}`, kw, ks, kb, dim, dim);
      const srcV = getWeights(`${vw}:${vs}:${vb}:${dim}:${dim}`, vw, vs, vb, dim, dim);
      const srcO = getWeights(`${ow}:${os}:${ob}:${dim}:${dim}`, ow, os, ob, dim, dim);
      qkTex = acquireInput(
        64,
        tokens,
        new Float32Array(state.memory.buffer, qkPtr, tokens * dim),
      );
      vTex = acquireInput(
        64,
        tokens,
        new Float32Array(state.memory.buffer, vPtr, tokens * dim),
      );
      qTex = acquireTarget(64, tokens);
      kTex = acquireTarget(64, tokens);
      vProj = acquireTarget(64, tokens);
      ctxTex = acquireTarget(64, tokens);
      outTex = acquireTarget(64, tokens);
      scoreTex = acquireTarget(keyGroups, rowCount);
      statsTex = acquireTarget(1, rowCount);

      function bindOut(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-att');
          }
          state.fboChecked = true;
        }
      }
      function project(inTex, src, dst) {
        bindOut(dst);
        gl.useProgram(state.attProj);
        gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), 64);
        gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, inTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, src.wTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
        gl.viewport(0, 0, 64, tokens);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      project(qkTex, srcQ, qTex);
      project(qkTex, srcK, kTex);
      project(vTex, srcV, vProj);

      bindOut(scoreTex);
      gl.useProgram(state.attScore);
      gl.uniform1i(uniformLocation(gl, state.attScore, 'uTokens'), tokens);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, qTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, kTex);
      gl.viewport(0, 0, keyGroups, rowCount);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindOut(statsTex);
      gl.useProgram(state.attSoftmax);
      gl.uniform1i(uniformLocation(gl, state.attSoftmax, 'uTokens'), tokens);
      gl.uniform1i(uniformLocation(gl, state.attSoftmax, 'uKeyGroups'), keyGroups);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, scoreTex);
      gl.viewport(0, 0, 1, rowCount);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindOut(ctxTex);
      gl.useProgram(state.attValue);
      gl.uniform1i(uniformLocation(gl, state.attValue, 'uTokens'), tokens);
      gl.uniform1i(uniformLocation(gl, state.attValue, 'uKeyGroups'), keyGroups);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, scoreTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, statsTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, vProj);
      gl.viewport(0, 0, 64, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      project(ctxTex, srcO, outTex);
      bindOut(outTex);
      const outView = new Float32Array(state.memory.buffer, outPtr, tokens * dim);
      gl.readPixels(0, 0, 64, tokens, gl.RGBA, gl.FLOAT, outView);
      state.stats.ok += 1;
      state.stats.okS += 1;
      state.stats.msS += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(64, tokens, qkTex);
      releaseInput(64, tokens, vTex);
      if (qTex) releaseTarget(64, tokens, qTex);
      if (kTex) releaseTarget(64, tokens, kTex);
      if (vProj) releaseTarget(64, tokens, vProj);
      if (ctxTex) releaseTarget(64, tokens, ctxTex);
      if (outTex) releaseTarget(64, tokens, outTex);
      if (scoreTex) releaseTarget(keyGroups, rowCount, scoreTex);
      if (statsTex) releaseTarget(1, rowCount, statsTex);
    }
  }

  function runSampleValue(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 22);
    const handle = P[0];
    const entry = state.pinned.get(handle);
    if (!entry) {
      state.stats.fallback += 1;
      return 0;
    }
    const offsetsPtr = P[1];
    const weightsPtr = P[2];
    const rectsPtr = P[3];
    const wPtr = P[4];
    const sPtr = P[5];
    const bPtr = P[6];
    const outPtr = P[7];
    const queries = P[17];
    const dim = P[18];
    const outProjW = P[19];
    const outProjS = P[20];
    const outProjB = P[21];
    if (
      queries <= 0 ||
      dim !== 256 ||
      entry.cols !== dim ||
      entry.tokens <= 0 ||
      dim % 4 !== 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const inCG = dim / 4;
    const pixQG = queries * 8;
    if (
      inCG + 1 > state.maxTex ||
      pixQG > state.maxTex ||
      queries > state.maxTex ||
      inCG > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-value q=${queries}`;
      return 0;
    }
    const gl = state.gl;
    const key = `${wPtr}:${sPtr}:${bPtr}:${dim}:${dim}`;
    let rectTex = null;
    let offTex = null;
    let wtsTex = null;
    let sTex = null;
    let outTex = null;
    let out2Tex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      const source = getWeights(key, wPtr, sPtr, bPtr, dim, dim);
      const rectView = new Float32Array(state.memory.buffer, rectsPtr, queries * 4);
      const offView = new Float32Array(state.memory.buffer, offsetsPtr, pixQG * 24);
      const wtsView = new Float32Array(state.memory.buffer, weightsPtr, pixQG * 12);
      rectTex = acquireInput(1, queries, rectView);
      offTex = acquireInput(6, pixQG, offView);
      wtsTex = acquireInput(3, pixQG, wtsView);
      sTex = acquireTarget(inCG + 1, pixQG);
      outTex = acquireTarget(inCG, queries);
      function bindOut(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-value');
          }
          state.fboChecked = true;
        }
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      bindOut(sTex);
      gl.useProgram(state.valueSample);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uH0'), P[8]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uW0'), P[9]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uS0'), P[10]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uH1'), P[11]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uW1'), P[12]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uS1'), P[13]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uH2'), P[14]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uW2'), P[15]);
      gl.uniform1i(uniformLocation(gl, state.valueSample, 'uS2'), P[16]);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, entry.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, rectTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, offTex);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, wtsTex);
      gl.viewport(0, 0, inCG + 1, pixQG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindOut(outTex);
      gl.useProgram(state.valueProject);
      gl.uniform1i(uniformLocation(gl, state.valueProject, 'uInCG'), inCG);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, sTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, source.wTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
      gl.viewport(0, 0, inCG, queries);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      const outView = new Float32Array(state.memory.buffer, outPtr, queries * dim);
      if (outProjW) {
        const srcOut = getWeights(
          `${outProjW}:${outProjS}:${outProjB}:${dim}:${dim}`,
          outProjW,
          outProjS,
          outProjB,
          dim,
          dim,
        );
        out2Tex = acquireTarget(inCG, queries);
        bindOut(out2Tex);
        gl.useProgram(state.attProj);
        gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), inCG);
        gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, outTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, srcOut.wTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcOut.sbTex);
        gl.viewport(0, 0, inCG, queries);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        gl.readPixels(0, 0, inCG, queries, gl.RGBA, gl.FLOAT, outView);
      } else {
        gl.readPixels(0, 0, inCG, queries, gl.RGBA, gl.FLOAT, outView);
      }
      state.stats.ok += 1;
      state.stats.okV += 1;
      state.stats.msV += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(1, queries, rectTex);
      releaseInput(6, pixQG, offTex);
      releaseInput(3, pixQG, wtsTex);
      if (sTex) releaseTarget(inCG + 1, pixQG, sTex);
      if (outTex) releaseTarget(inCG, queries, outTex);
      if (out2Tex) releaseTarget(inCG, queries, out2Tex);
    }
  }

  function backboneDwPass(P, inputTexOverride) {
    const inputPtr = P[0];
    const inC = P[1];
    const layerOut = P[2];
    const inH = P[3];
    const inW = P[4];
    const residual = P[5];
    const midC = P[45];
    const outC = P[49];
    const outPtr = P[50];
    const spatial = inH * inW;
    if (
      inC <= 0 ||
      layerOut <= 0 ||
      midC <= 0 ||
      outC <= 0 ||
      inC % 4 !== 0 ||
      layerOut % 4 !== 0 ||
      midC % 4 !== 0 ||
      outC % 4 !== 0 ||
      spatial <= 0 ||
      inH <= 0 ||
      inW <= 0 ||
      (residual && inC !== outC)
    ) {
      return null;
    }
    if (state.maxTex < 2048) {
      return null;
    }
    const gl = state.gl;
    const wN = Math.ceil(spatial / 4);
    const padded = wN * 4;
    const pixW = 2048;
    const pixRows = Math.ceil(spatial / pixW);
    const inCG = inC / 4;
    const layerCG = layerOut / 4;
    const midCG = midC / 4;
    const outCG = outC / 4;
    const concatChannels = inC + 6 * layerOut;
    const concatCG = inCG + 6 * layerCG;
    const inAtlasH = pixRows * inCG;
    const layerAtlasH = pixRows * layerCG;
    const concatAtlasH = pixRows * concatCG;
    if (
      wN > state.maxTex ||
      inC > state.maxTex ||
      layerOut > state.maxTex ||
      midC > state.maxTex ||
      outC > state.maxTex ||
      concatAtlasH > state.maxTex ||
      9 * layerOut > state.maxTex ||
      layerCG > state.maxTex
    ) {
      return null;
    }
    let inputTex = null;
    let concatAtlas = null;
    let midAtlas = null;
    let attLayers = null;
    let attAgg0 = null;
    let attAgg1 = null;
    let midMat = null;
    let outMat = null;
    let checkedA = false;
    let checkedB = false;
    let acquiredInput = false;
    let success = false;
    try {
      if (inputTexOverride) {
        inputTex = inputTexOverride;
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * spatial);
        let inputData = inputView;
        if (padded !== spatial) {
          inputData = acquireTmp(inC * padded);
          for (let c = 0; c < inC; c += 1) {
            inputData.set(
              inputView.subarray(c * spatial, (c + 1) * spatial),
              c * padded,
            );
          }
        }
        inputTex = acquireInput(wN, inC, inputData);
        acquiredInput = true;
      }
      concatAtlas = acquireTarget(pixW, concatAtlasH);
      midAtlas = acquireTarget(pixW, layerAtlasH);
      attLayers = [
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
      ];
      attAgg0 = [
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
      ];
      attAgg1 = [
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
      ];
      midMat = acquireTarget(wN, midC);
      outMat = acquireTarget(wN, outC);

      function bindFb1(att) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked && !checkedA) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-bbdw-a');
          }
          checkedA = true;
          if (checkedB) state.fboChecked = true;
        }
      }
      function bindFb2(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked && !checkedB) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-bbdw-b');
          }
          checkedB = true;
          if (checkedA) state.fboChecked = true;
        }
      }
      function bindUnits(texs) {
        for (let i = 0; i < texs.length; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, texs[i]);
        }
      }

      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      bindFb2(concatAtlas);
      gl.useProgram(state.matrixToAtlas);
      gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.viewport(0, 0, pixW, inAtlasH);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      for (let i = 0; i < 6; i += 1) {
        const off = 6 + i * 6;
        const c1w = P[off];
        const c1s = P[off + 1];
        const c1b = P[off + 2];
        const dwW = P[off + 3];
        const dwS = P[off + 4];
        const dwB = P[off + 5];
        const layerInC = i === 0 ? inC : layerOut;
        const inOffCG = i === 0 ? 0 : inCG + (i - 1) * layerCG;
        const srcC1 = getWeightsGen(
          `kg:${c1w}:${c1s}:${c1b}:${layerInC}:${layerOut}:1:1`,
          c1w,
          c1s,
          c1b,
          layerInC,
          layerOut,
          1,
          1,
        );
        bindFb1(attLayers);
        gl.useProgram(state.convGen);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), layerInC / 4);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), layerOut);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), inOffCG);
        bindUnits([srcC1.wTex, concatAtlas, srcC1.sbTex]);
        gl.viewport(0, 0, wN, layerCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        bindFb2(midAtlas);
        gl.useProgram(state.packAtlasAct);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uCGOffset'), 0);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uAct'), 0);
        bindUnits(attLayers);
        gl.viewport(0, 0, pixW, layerAtlasH);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const srcDw = getWeightsDepthwise(
          `kdw:${dwW}:${dwS}:${dwB}:${layerOut}:5:5`,
          dwW,
          dwS,
          dwB,
          layerOut,
          5,
          5,
        );
        bindFb1(attLayers);
        gl.useProgram(state.convDw);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uOutW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadH'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadW'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uTaps'), 25);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uKw'), 5);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPixRows'), pixRows);
        bindUnits([srcDw.wTex, midAtlas, srcDw.sbTex]);
        gl.viewport(0, 0, wN, layerCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const outOffCG = inCG + i * layerCG;
        bindFb2(concatAtlas);
        gl.useProgram(state.packAtlasAct);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uCGOffset'), outOffCG);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uAct'), 1);
        bindUnits(attLayers);
        gl.viewport(0, outOffCG * pixRows, pixW, layerAtlasH);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      const aw0 = P[42];
      const as0 = P[43];
      const ab0 = P[44];
      const srcAgg0 = getWeightsGen(
        `kg:${aw0}:${as0}:${ab0}:${concatChannels}:${midC}:1:1`,
        aw0,
        as0,
        ab0,
        concatChannels,
        midC,
        1,
        1,
      );
      bindFb1(attAgg0);
      gl.useProgram(state.convGen);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), concatCG);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), midC);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
      bindUnits([srcAgg0.wTex, concatAtlas, srcAgg0.sbTex]);
      gl.viewport(0, 0, wN, midCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2(midMat);
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 1);
      bindUnits(attAgg0);
      gl.viewport(0, 0, wN, midC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      const aw1 = P[46];
      const as1 = P[47];
      const ab1 = P[48];
      const srcAgg1 = getWeights(
        `${aw1}:${as1}:${ab1}:${midC}:${outC}`,
        aw1,
        as1,
        ab1,
        midC,
        outC,
      );
      bindFb1(attAgg1);
      gl.useProgram(state.conv);
      gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), midC);
      bindUnits([srcAgg1.wTex, midMat, srcAgg1.sbTex]);
      gl.viewport(0, 0, wN, outCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2(outMat);
      if (residual) {
        gl.useProgram(state.packReluAdd);
        bindUnits([attAgg1[0], attAgg1[1], attAgg1[2], attAgg1[3], inputTex]);
      } else {
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 1);
        bindUnits(attAgg1);
      }
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      success = true;
      return { outMat, wN, outC, spatial, padded };
    } catch (error) {
      state.enabled = false;
      state.reason = String(error && error.message ? error.message : error);
      return null;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (acquiredInput) releaseInput(wN, inC, inputTex);
      if (concatAtlas) releaseTarget(2048, concatAtlasH, concatAtlas);
      if (midAtlas) releaseTarget(2048, layerAtlasH, midAtlas);
      if (attLayers) {
        for (const tex of attLayers) releaseTarget(wN, layerCG, tex);
      }
      if (attAgg0) {
        for (const tex of attAgg0) releaseTarget(wN, midCG, tex);
      }
      if (attAgg1) {
        for (const tex of attAgg1) releaseTarget(wN, outCG, tex);
      }
      if (midMat) releaseTarget(wN, midC, midMat);
      if (outMat && !success) releaseTarget(wN, outC, outMat);
    }
  }


  function readMatrixOut(tex, wN, outC, spatial, outPtr) {
    const gl = state.gl;
    const padded = wN * 4;
    gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
    gl.framebufferTexture2D(
      gl.FRAMEBUFFER,
      gl.COLOR_ATTACHMENT0,
      gl.TEXTURE_2D,
      tex,
      0,
    );
    gl.readBuffer(gl.COLOR_ATTACHMENT0);
    const outView = new Float32Array(state.memory.buffer, outPtr, outC * spatial);
    if (padded === spatial) {
      gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
    } else {
      const tmp = acquireTmp(outC * padded);
      gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
      for (let oc = 0; oc < outC; oc += 1) {
        outView.set(tmp.subarray(oc * padded, oc * padded + spatial), oc * spatial);
      }
    }
  }

  function runBackboneDwBlock(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 56);
    const outPtr = P[50];
    const projW = P[51];
    const projS = P[52];
    const projB = P[53];
    const projOutC = P[54];
    const inputHandle = P[55];
    let inputOverride = null;
    if (inputHandle) {
      const wNb = Math.ceil((P[3] * P[4]) / 4);
      const pin = state.pinned.get(inputHandle);
      if (!pin || pin.matrixW !== wNb || pin.matrixC !== P[1]) {
        state.stats.fallback += 1;
        return 0;
      }
      inputOverride = pin.tex;
    }
    const res = backboneDwPass(P, inputOverride);
    if (!res) {
      state.stats.fallback += 1;
      state.stats.errors += 1;
      return 0;
    }
    let attProj = null;
    let projMat = null;
    try {
      let featureTex = res.outMat;
      let featureC = res.outC;
      if (projW) {
        if (projOutC % 4 !== 0) throw new Error('proj-bad-args');
        const projCG = projOutC / 4;
        const srcProj = getWeights(
          `${projW}:${projS}:${projB}:${res.outC}:${projOutC}`,
          projW,
          projS,
          projB,
          res.outC,
          projOutC,
        );
        attProj = [
          acquireTarget(res.wN, projCG),
          acquireTarget(res.wN, projCG),
          acquireTarget(res.wN, projCG),
          acquireTarget(res.wN, projCG),
        ];
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            attProj[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwb-proj-a');
          }
        }
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), res.outC);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, res.outMat);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.sbTex);
        gl.viewport(0, 0, res.wN, projCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        projMat = acquireTarget(res.wN, projOutC);
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          projMat,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwb-proj-b');
          }
          state.fboChecked = true;
        }
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, attProj[i]);
        }
        gl.viewport(0, 0, res.wN, projOutC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        featureTex = projMat;
        featureC = projOutC;
      }
      readMatrixOut(featureTex, res.wN, featureC, res.spatial, outPtr);
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      if (projMat) releaseTarget(res.wN, projOutC, projMat);
      if (attProj) {
        for (const tex of attProj) releaseTarget(res.wN, projOutC / 4, tex);
      }
      releaseTarget(res.wN, res.outC, res.outMat);
      return 0;
    }
    gl.bindVertexArray(null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    if (projMat) releaseTarget(res.wN, projOutC, projMat);
    if (attProj) {
      for (const tex of attProj) releaseTarget(res.wN, projOutC / 4, tex);
    }
    releaseTarget(res.wN, res.outC, res.outMat);
    state.stats.ok += 1;
    state.stats.okD2 += 1;
    state.stats.msD2 += performance.now() - t0;
    return 1;
  }

  function runBackboneDwChain(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const head = new Uint32Array(state.memory.buffer, paramsPtr, 2);
    const count = head[0];
    const outPtr = head[1];
    if (count <= 0 || count > 8) {
      state.stats.fallback += 1;
      return 0;
    }
    const extra = new Uint32Array(
      state.memory.buffer,
      paramsPtr + (2 + count * 51) * 4,
      11,
    );
    const dwW = extra[0];
    const dwS = extra[1];
    const dwB = extra[2];
    const fullOutPtr = extra[3];
    const projW = extra[4];
    const projS = extra[5];
    const projB = extra[6];
    const projOutC = extra[7];
    const inputHandle = extra[8];
    const holdOut = extra[9] !== 0;
    const handleOutPtr = extra[10];
    let inputPinTex = null;
    if (inputHandle) {
      const PB0 = new Uint32Array(state.memory.buffer, paramsPtr + 2 * 4, 51);
      const wNb = Math.ceil((PB0[3] * PB0[4]) / 4);
      const pin = state.pinned.get(inputHandle);
      if (!pin || pin.matrixW !== wNb || pin.matrixC !== PB0[1]) {
        state.stats.fallback += 1;
        return 0;
      }
      inputPinTex = pin.tex;
    }
    let curTex = null;
    let curFromPin = false;
    let curW = 0;
    let curC = 0;
    let curSpatial = 0;
    let inH = 0;
    let inW = 0;
    let fullAtlas = null;
    let fullAtlasH = 0;
    let attDw = null;
    let attDwW = 0;
    let attDwCG = 0;
    let dwOutTex = null;
    let dwOutW = 0;
    let attProj = null;
    let projMat = null;
    try {
      if (inputPinTex) {
        curTex = inputPinTex;
        curFromPin = true;
      }
      for (let b = 0; b < count; b += 1) {
        const off = paramsPtr + (2 + b * 51) * 4;
        const PB = new Uint32Array(state.memory.buffer, off, 51);
        if (b === 0) {
          inH = PB[3];
          inW = PB[4];
        }
        const res = backboneDwPass(PB, curTex);
        if (!res) {
          if (curTex && !curFromPin) releaseTarget(curW, curC, curTex);
          state.stats.fallback += 1;
          state.stats.errors += 1;
          return 0;
        }
        if (curTex && !curFromPin) releaseTarget(curW, curC, curTex);
        curTex = res.outMat;
        curFromPin = false;
        curW = res.wN;
        curC = res.outC;
        curSpatial = res.spatial;
      }
      if (projW) {
        if (!fullOutPtr || !dwW || projOutC % 4 !== 0) throw new Error('proj-bad-args');
        const projCG = projOutC / 4;
        const srcProj = getWeights(
          `${projW}:${projS}:${projB}:${curC}:${projOutC}`,
          projW,
          projS,
          projB,
          curC,
          projOutC,
        );
        attProj = [
          acquireTarget(curW, projCG),
          acquireTarget(curW, projCG),
          acquireTarget(curW, projCG),
          acquireTarget(curW, projCG),
        ];
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            attProj[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwchain-proj-a');
          }
        }
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), curC);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, curTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.sbTex);
        gl.viewport(0, 0, curW, projCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        projMat = acquireTarget(curW, projOutC);
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          projMat,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwchain-proj-b');
          }
        }
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, attProj[i]);
        }
        gl.viewport(0, 0, curW, projOutC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      if (dwW) {
        if (fullOutPtr) {
          if (projMat) {
            readMatrixOut(projMat, curW, projOutC, curSpatial, fullOutPtr);
          } else {
            readMatrixOut(curTex, curW, curC, curSpatial, fullOutPtr);
          }
        }
        const pixW = 2048;
        const pixRows = Math.ceil(curSpatial / pixW);
        const outCG = curC / 4;
        fullAtlas = acquireTarget(pixW, pixRows * outCG);
        fullAtlasH = pixRows * outCG;
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          fullAtlas,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwchain-a');
          }
        }
        gl.useProgram(state.matrixToAtlas);
        gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, curTex);
        gl.viewport(0, 0, pixW, pixRows * outCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const oh = inH >> 1;
        const ow = inW >> 1;
        const outSpatial = oh * ow;
        const wNd = Math.ceil(outSpatial / 4);
        const dwOutCG = curC / 4;
        if (wNd > state.maxTex) throw new Error('dwchain-tex-limit');
        const srcDw = getWeightsDepthwise(
          `kdw:${dwW}:${dwS}:${dwB}:${curC}:3:3`,
          dwW,
          dwS,
          dwB,
          curC,
          3,
          3,
        );
        attDwW = wNd;
        attDwCG = dwOutCG;
        attDw = [
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
        ];
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            attDw[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwchain-b');
          }
        }
        gl.useProgram(state.convDw);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uOutW'), ow);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideH'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideW'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uTaps'), 9);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uKw'), 3);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPixRows'), pixRows);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcDw.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, fullAtlas);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcDw.sbTex);
        gl.viewport(0, 0, wNd, dwOutCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        dwOutTex = acquireTarget(wNd, curC);
        dwOutW = wNd;
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dwOutTex,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-dwchain-c');
          }
          state.fboChecked = true;
        }
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, attDw[i]);
        }
        gl.viewport(0, 0, wNd, curC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        if (holdOut && handleOutPtr) {
          const handle = state.pinSeq + 1;
          state.pinSeq = handle;
          state.pinned.set(handle, {
            tex: dwOutTex,
            tokens: curC,
            cols: wNd,
            matrixW: wNd,
            matrixC: curC,
          });
          new Int32Array(state.memory.buffer, handleOutPtr, 1)[0] = handle;
          dwOutTex = null;
        } else {
          readMatrixOut(dwOutTex, wNd, curC, outSpatial, outPtr);
        }
        releaseTarget(pixW, fullAtlasH, fullAtlas);
        fullAtlas = null;
        for (const tex of attDw) releaseTarget(attDwW, attDwCG, tex);
        attDw = null;
        if (dwOutTex) releaseTarget(dwOutW, curC, dwOutTex);
        dwOutTex = null;
        if (projMat) releaseTarget(curW, projOutC, projMat);
        projMat = null;
        if (attProj) {
          for (const tex of attProj) releaseTarget(curW, projOutC / 4, tex);
          attProj = null;
        }
      } else {
        readMatrixOut(curTex, curW, curC, curSpatial, outPtr);
      }
      if (curTex && !curFromPin) releaseTarget(curW, curC, curTex);
      curTex = null;
      state.stats.ok += 1;
      state.stats.okD2 += count;
      state.stats.msD2 += performance.now() - t0;
      return 1;
    } catch (error) {
      if (curTex && !curFromPin) releaseTarget(curW, curC, curTex);
      if (fullAtlas) releaseTarget(2048, fullAtlasH, fullAtlas);
      if (attDw) {
        for (const tex of attDw) releaseTarget(attDwW, attDwCG, tex);
      }
      if (dwOutTex) releaseTarget(dwOutW, curC, dwOutTex);
      if (projMat) releaseTarget(curW, projOutC, projMat);
      if (attProj) {
        for (const tex of attProj) releaseTarget(curW, projOutC / 4, tex);
      }
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.gl.bindVertexArray(null);
      state.gl.bindFramebuffer(state.gl.FRAMEBUFFER, null);
    }
  }

  function runBackboneBlock(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 43);
    const inputPtr = P[0];
    const inC = P[1];
    const layerOut = P[2];
    const inH = P[3];
    const inW = P[4];
    const midC = P[26];
    const outC = P[30];
    const outPtr = P[31];
    const dwW = P[32];
    const dwS = P[33];
    const dwB = P[34];
    const fullOutPtr = P[35];
    const projW = P[36];
    const projS = P[37];
    const projB = P[38];
    const projOutC = P[39];
    const inputHandle = P[40];
    const holdOut = P[41] !== 0;
    const handleOutPtr = P[42];
    const spatial = inH * inW;
    if (
      inC <= 0 ||
      layerOut <= 0 ||
      midC <= 0 ||
      outC <= 0 ||
      inC % 4 !== 0 ||
      layerOut % 4 !== 0 ||
      midC % 4 !== 0 ||
      outC % 4 !== 0 ||
      spatial <= 0 ||
      inH <= 0 ||
      inW <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const wN = Math.ceil(spatial / 4);
    const padded = wN * 4;
    const pixW = 2048;
    const pixRows = Math.ceil(spatial / pixW);
    const inCG = inC / 4;
    const layerCG = layerOut / 4;
    const midCG = midC / 4;
    const outCG = outC / 4;
    const concatChannels = inC + 6 * layerOut;
    const concatCG = inCG + 6 * layerCG;
    const inAtlasH = pixRows * inCG;
    const layerAtlasH = pixRows * layerCG;
    const concatAtlasH = pixRows * concatCG;
    if (
      wN > state.maxTex ||
      inC > state.maxTex ||
      layerOut > state.maxTex ||
      midC > state.maxTex ||
      outC > state.maxTex ||
      concatAtlasH > state.maxTex ||
      9 * layerOut > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-bb wN=${wN} atlasH=${concatAtlasH}`;
      return 0;
    }
    let inputTex = null;
    let inputPinned = false;
    let inputPin = null;
    if (inputHandle) {
      inputPin = state.pinned.get(inputHandle);
      if (!inputPin || inputPin.matrixW !== wN || inputPin.matrixC !== inC) {
        state.stats.fallback += 1;
        return 0;
      }
    }
    let concatAtlas = null;
    let attLayers = null;
    let attAgg0 = null;
    let attAgg1 = null;
    let midTex = null;
    let outTex = null;
    let fullAtlas = null;
    let attDw = null;
    let dwOutTex = null;
    let attProj = null;
    let projMat = null;
    let checkedA = false;
    let checkedB = false;
    try {
      if (inputPin) {
        inputTex = inputPin.tex;
        inputPinned = true;
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * spatial);
        let inputData = inputView;
        if (padded !== spatial) {
          inputData = acquireTmp(inC * padded);
          for (let c = 0; c < inC; c += 1) {
            inputData.set(
              inputView.subarray(c * spatial, (c + 1) * spatial),
              c * padded,
            );
          }
        }
        inputTex = acquireInput(wN, inC, inputData);
      }
      concatAtlas = acquireTarget(pixW, concatAtlasH);
      attLayers = [
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
        acquireTarget(wN, layerCG),
      ];
      attAgg0 = [
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
        acquireTarget(wN, midCG),
      ];
      attAgg1 = [
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
        acquireTarget(wN, outCG),
      ];
      midTex = acquireTarget(wN, midC);
      outTex = acquireTarget(wN, outC);

      function bindFb1(att) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked && !checkedA) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-bb-a');
          }
          checkedA = true;
          if (checkedB) state.fboChecked = true;
        }
      }
      function bindFb2(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked && !checkedB) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-bb-b');
          }
          checkedB = true;
          if (checkedA) state.fboChecked = true;
        }
      }

      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      bindFb2(concatAtlas);
      gl.useProgram(state.matrixToAtlas);
      gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.viewport(0, 0, pixW, inAtlasH);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      for (let i = 0; i < 6; i += 1) {
        const off = 5 + i * 3;
        const lw = P[off];
        const ls = P[off + 1];
        const lb = P[off + 2];
        const layerInC = i === 0 ? inC : layerOut;
        const inOffCG = i === 0 ? 0 : inCG + (i - 1) * layerCG;
        const src = getWeights3(
          `k3:${lw}:${ls}:${lb}:${layerInC}:${layerOut}`,
          lw,
          ls,
          lb,
          layerInC,
          layerOut,
        );
        bindFb1(attLayers);
        gl.useProgram(state.conv3);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uOutW'), inW);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uStride'), 1);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCG'), layerInC / 4);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uM'), layerOut);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCGOffset'), inOffCG);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, concatAtlas);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
        gl.viewport(0, 0, wN, layerCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const outOffCG = inCG + i * layerCG;
        bindFb2(concatAtlas);
        gl.useProgram(state.packAtlasAct);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uCGOffset'), outOffCG);
        gl.uniform1i(uniformLocation(gl, state.packAtlasAct, 'uAct'), 1);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, attLayers[0]);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, attLayers[1]);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, attLayers[2]);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, attLayers[3]);
        gl.viewport(0, outOffCG * pixRows, pixW, layerAtlasH);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      const aw0 = P[23];
      const as0 = P[24];
      const ab0 = P[25];
      const srcAgg0 = getWeightsGen(
        `kg:${aw0}:${as0}:${ab0}:${concatChannels}:${midC}:1:1`,
        aw0,
        as0,
        ab0,
        concatChannels,
        midC,
        1,
        1,
      );
      bindFb1(attAgg0);
      gl.useProgram(state.convGen);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), inW);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), concatCG);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), midC);
      gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, srcAgg0.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, concatAtlas);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, srcAgg0.sbTex);
      gl.viewport(0, 0, wN, midCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2(midTex);
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, attAgg0[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, attAgg0[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, attAgg0[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, attAgg0[3]);
      gl.viewport(0, 0, wN, midC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      const aw1 = P[27];
      const as1 = P[28];
      const ab1 = P[29];
      const srcAgg1 = getWeights(
        `${aw1}:${as1}:${ab1}:${midC}:${outC}`,
        aw1,
        as1,
        ab1,
        midC,
        outC,
      );
      bindFb1(attAgg1);
      gl.useProgram(state.conv);
      gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), midC);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, srcAgg1.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, midTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, srcAgg1.sbTex);
      gl.viewport(0, 0, wN, outCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2(outTex);
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, attAgg1[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, attAgg1[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, attAgg1[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, attAgg1[3]);
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      let featureTex = outTex;
      let featureC = outC;
      if (projW) {
        if (!fullOutPtr || projOutC % 4 !== 0) throw new Error('proj-bad-args');
        const projCG = projOutC / 4;
        const srcProj = getWeights(
          `${projW}:${projS}:${projB}:${outC}:${projOutC}`,
          projW,
          projS,
          projB,
          outC,
          projOutC,
        );
        attProj = [
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
        ];
        bindFb1(attProj);
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), outC);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, outTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.sbTex);
        gl.viewport(0, 0, wN, projCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        projMat = acquireTarget(wN, projOutC);
        bindFb2(projMat);
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, attProj[i]);
        }
        gl.viewport(0, 0, wN, projOutC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        featureTex = projMat;
        featureC = projOutC;
      }
      if (dwW) {
        if (outC % 4 !== 0) throw new Error('stems-downsample-outc');
        if (fullOutPtr) {
          readMatrixOut(featureTex, wN, featureC, spatial, fullOutPtr);
        }
        const dwAtlasH = pixRows * outCG;
        fullAtlas = acquireTarget(pixW, dwAtlasH);
        bindFb2(fullAtlas);
        gl.useProgram(state.matrixToAtlas);
        gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, outTex);
        gl.viewport(0, 0, pixW, dwAtlasH);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        const oh = (inH + 2 - 3) / 2 + 1;
        const ow = (inW + 2 - 3) / 2 + 1;
        const ohI = oh | 0;
        const owI = ow | 0;
        const outSpatial = ohI * owI;
        const wNd = Math.ceil(outSpatial / 4);
        const dwOutCG = outC / 4;
        if (wNd > state.maxTex) throw new Error('stems-downsample-tex');
        const srcDw = getWeightsDepthwise(
          `kdw:${dwW}:${dwS}:${dwB}:${outC}:3:3`,
          dwW,
          dwS,
          dwB,
          outC,
          3,
          3,
        );
        attDw = [
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
          acquireTarget(wNd, dwOutCG),
        ];
        bindFb1(attDw);
        gl.useProgram(state.convDw);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uOutW'), owI);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideH'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uStrideW'), 2);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPadW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uTaps'), 9);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uKw'), 3);
        gl.uniform1i(uniformLocation(gl, state.convDw, 'uPixRows'), pixRows);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcDw.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, fullAtlas);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcDw.sbTex);
        gl.viewport(0, 0, wNd, dwOutCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        dwOutTex = acquireTarget(wNd, outC);
        bindFb2(dwOutTex);
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, attDw[0]);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, attDw[1]);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, attDw[2]);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, attDw[3]);
        gl.viewport(0, 0, wNd, outC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        if (holdOut && handleOutPtr) {
          const handle = state.pinSeq + 1;
          state.pinSeq = handle;
          state.pinned.set(handle, {
            tex: dwOutTex,
            tokens: outC,
            cols: wNd,
            matrixW: wNd,
            matrixC: outC,
          });
          new Int32Array(state.memory.buffer, handleOutPtr, 1)[0] = handle;
          dwOutTex = null;
        } else {
          gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
          gl.readBuffer(gl.COLOR_ATTACHMENT0);
          const outView = new Float32Array(state.memory.buffer, outPtr, outC * outSpatial);
          const dwPadded = wNd * 4;
          if (dwPadded === outSpatial) {
            gl.readPixels(0, 0, wNd, outC, gl.RGBA, gl.FLOAT, outView);
          } else {
            const tmp = acquireTmp(outC * dwPadded);
            gl.readPixels(0, 0, wNd, outC, gl.RGBA, gl.FLOAT, tmp);
            for (let oc = 0; oc < outC; oc += 1) {
              outView.set(
                tmp.subarray(oc * dwPadded, oc * dwPadded + outSpatial),
                oc * outSpatial,
              );
            }
          }
        }
      } else if (projW) {
        readMatrixOut(featureTex, wN, featureC, spatial, outPtr);
      } else {
        const outView = new Float32Array(state.memory.buffer, outPtr, outC * spatial);
        if (padded === spatial) {
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
        } else {
          const tmp = acquireTmp(outC * padded);
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
          for (let oc = 0; oc < outC; oc += 1) {
            outView.set(tmp.subarray(oc * padded, oc * padded + spatial), oc * spatial);
          }
        }
      }
      state.stats.ok += 1;
      state.stats.okH += 1;
      state.stats.msH += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (!inputPinned) releaseInput(wN, inC, inputTex);
      if (concatAtlas) releaseTarget(2048, concatAtlasH, concatAtlas);
      if (attLayers) {
        for (const tex of attLayers) releaseTarget(wN, layerCG, tex);
      }
      if (attAgg0) {
        for (const tex of attAgg0) releaseTarget(wN, midCG, tex);
      }
      if (attAgg1) {
        for (const tex of attAgg1) releaseTarget(wN, outCG, tex);
      }
      if (midTex) releaseTarget(wN, midC, midTex);
      if (outTex) releaseTarget(wN, outC, outTex);
      if (fullAtlas) releaseTarget(pixW, pixRows * outCG, fullAtlas);
      if (attDw) {
        for (const tex of attDw) releaseTarget(Math.ceil(((inH / 2) | 0) * ((inW / 2) | 0) / 4), outCG, tex);
      }
      if (dwOutTex) releaseTarget(Math.ceil(((inH / 2) | 0) * ((inW / 2) | 0) / 4), outC, dwOutTex);
      if (attProj) {
        for (const tex of attProj) releaseTarget(wN, projOutC / 4, tex);
      }
      if (projMat) releaseTarget(wN, projOutC, projMat);
    }
  }

  function runS2rClosure(adjPtr, n, outPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (n <= 0 || n % 4 !== 0) {
      state.stats.fallback += 1;
      return 0;
    }
    const wN = n / 4;
    if (wN > state.maxTex || n > state.maxTex) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-s2r n=${n}`;
      return 0;
    }
    const gl = state.gl;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    let texA = null;
    let texA2 = null;
    let texOut = null;
    try {
      const adj = new Float32Array(state.memory.buffer, adjPtr, n * n);
      texA = acquireInput(wN, n, adj);
      texA2 = acquireTarget(wN, n);
      texOut = acquireTarget(wN, n);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
      gl.useProgram(state.s2rClosure);
      gl.uniform1i(uniformLocation(gl, state.s2rClosure, 'uK4'), wN);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texA);
      gl.viewport(0, 0, wN, n);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        texA2,
        0,
      );
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-s2r');
        }
      }
      gl.uniform1i(uniformLocation(gl, state.s2rClosure, 'uMode'), 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, texA);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        texOut,
        0,
      );
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-s2r-out');
        }
        state.fboChecked = true;
      }
      gl.uniform1i(uniformLocation(gl, state.s2rClosure, 'uMode'), 1);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, texA2);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      readMatrixOut(texOut, wN, n, n, outPtr);
      state.fp32 = prevFp32;
      releaseInput(wN, n, texA);
      releaseTarget(wN, n, texA2);
      releaseTarget(wN, n, texOut);
      texA = null;
      texA2 = null;
      texOut = null;
      state.stats.ok += 1;
      state.stats.okR += 1;
      state.stats.msR += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      state.fp32 = prevFp32;
      if (texA) releaseInput(wN, n, texA);
      if (texA2) releaseTarget(wN, n, texA2);
      if (texOut) releaseTarget(wN, n, texOut);
      return 0;
    }
  }

  function runCspBlock(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 41);
    const inputPtr = P[0];
    const inC = P[1];
    const inH = P[2];
    const inW = P[3];
    const outC = P[4];
    const rawOutPtr = P[32];
    const projW = P[33];
    const projS = P[34];
    const projB = P[35];
    const projOutC = P[36];
    const rawHold = P[37] !== 0;
    const rawHandleOutPtr = P[38];
    const inputHandle = P[39];
    const inputHandleB = P[40];
    const spatial = inH * inW;
    if (
      inC <= 0 ||
      outC <= 0 ||
      inC % 4 !== 0 ||
      outC % 4 !== 0 ||
      spatial <= 0 ||
      inH <= 0 ||
      inW <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const wN = Math.ceil(spatial / 4);
    const padded = wN * 4;
    const pixW = 2048;
    const pixRows = Math.ceil(spatial / pixW);
    const atlasH = pixRows * (outC / 4);
    if (
      wN > state.maxTex ||
      inC > state.maxTex ||
      outC > state.maxTex ||
      atlasH > state.maxTex ||
      9 * outC > state.maxTex ||
      outC > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-csp wN=${wN} atlasH=${atlasH}`;
      return 0;
    }
    const c1w = P[5];
    const c1s = P[6];
    const c1b = P[7];
    const c2w = P[8];
    const c2s = P[9];
    const c2b = P[10];
    let inputPinA = null;
    let inputPinB = null;
    const partACval = P[31];
    const rowsAval = partACval > 0 && partACval < inC ? partACval : inC;
    const rowsBval = inC - rowsAval;
    if (inputHandle || inputHandleB) {
      if (padded !== spatial) {
        state.stats.fallback += 1;
        return 0;
      }
      if (inputHandle) {
        const pin = state.pinned.get(inputHandle);
        if (!pin || pin.matrixW !== wN || pin.matrixC !== rowsAval) {
          state.stats.fallback += 1;
          return 0;
        }
        inputPinA = pin;
      } else if (rowsAval > 0 && !inputPtr) {
        state.stats.fallback += 1;
        return 0;
      }
      if (inputHandleB) {
        const pin = state.pinned.get(inputHandleB);
        if (
          rowsBval <= 0 ||
          !pin ||
          pin.matrixW !== wN ||
          pin.matrixC !== rowsBval
        ) {
          state.stats.fallback += 1;
          return 0;
        }
        inputPinB = pin;
      } else if (rowsBval > 0 && !P[30]) {
        state.stats.fallback += 1;
        return 0;
      }
    }
    let inputTex = null;
    let inputIsTarget = false;
    let attA = null;
    let attB = null;
    let matX1 = null;
    let matX2 = null;
    let matOut = null;
    let atlas0 = null;
    let atlas1 = null;
    let attProj = null;
    let projMat = null;
    try {
      const srcC1 = getWeights(
        `${c1w}:${c1s}:${c1b}:${inC}:${outC}`,
        c1w,
        c1s,
        c1b,
        inC,
        outC,
      );
      const srcC2 = getWeights(
        `${c2w}:${c2s}:${c2b}:${inC}:${outC}`,
        c2w,
        c2s,
        c2b,
        inC,
        outC,
      );
      const partBPtr = P[30];
      const partAC = P[31];
      if (inputPinA || inputPinB) {
        const rowsA = rowsAval;
        const rowsB = rowsBval;
        inputTex = acquireTarget(wN, inC);
        inputIsTarget = true;
        if (rowsA > 0 && !inputPinA) {
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, inputTex);
          const viewA = new Float32Array(state.memory.buffer, inputPtr, rowsA * spatial);
          gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, wN, rowsA, gl.RGBA, gl.FLOAT, viewA);
        }
        if (rowsB > 0 && !inputPinB) {
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, inputTex);
          const viewB = new Float32Array(state.memory.buffer, partBPtr, rowsB * spatial);
          gl.texSubImage2D(
            gl.TEXTURE_2D,
            0,
            0,
            rowsA,
            wN,
            rowsB,
            gl.RGBA,
            gl.FLOAT,
            viewB,
          );
        }
        const copyRows = (tex, rowOffset, rows) => {
          gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0,
            gl.TEXTURE_2D,
            inputTex,
            0,
          );
          gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
          if (!state.fboChecked) {
            if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
              throw new Error('framebuffer-incomplete-csp-pin');
            }
          }
          gl.useProgram(state.copyRows);
          gl.uniform1i(uniformLocation(gl, state.copyRows, 'uRowOffset'), rowOffset);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.viewport(0, rowOffset, wN, rows);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
        };
        if (inputPinA) copyRows(inputPinA.tex, 0, rowsA);
        if (inputPinB) copyRows(inputPinB.tex, rowsA, rowsB);
      } else if (partBPtr && partAC > 0 && partAC < inC && padded === spatial) {
        inputTex = acquireTarget(wN, inC);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, inputTex);
        const viewA = new Float32Array(state.memory.buffer, inputPtr, partAC * spatial);
        const viewB = new Float32Array(
          state.memory.buffer,
          partBPtr,
          (inC - partAC) * spatial,
        );
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, wN, partAC, gl.RGBA, gl.FLOAT, viewA);
        gl.texSubImage2D(
          gl.TEXTURE_2D,
          0,
          0,
          partAC,
          wN,
          inC - partAC,
          gl.RGBA,
          gl.FLOAT,
          viewB,
        );
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * spatial);
        let inputData = inputView;
        if (padded !== spatial) {
          inputData = acquireTmp(inC * padded);
          for (let c = 0; c < inC; c += 1) {
            inputData.set(
              inputView.subarray(c * spatial, (c + 1) * spatial),
              c * padded,
            );
          }
        }
        inputTex = acquireInput(wN, inC, inputData);
      }
      attA = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      attB = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      matX1 = acquireTarget(wN, outC);
      matX2 = acquireTarget(wN, outC);
      matOut = acquireTarget(wN, outC);
      atlas0 = acquireTarget(pixW, atlasH);
      atlas1 = acquireTarget(pixW, atlasH);

      function bindFb1(att) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          throw new Error('framebuffer-incomplete-csp-a');
        }
      }
      function bindFb2(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-csp-b');
          }
          state.fboChecked = true;
        }
      }
      function drawConvPass(inTex, inCh, src, outCh, actVal, att, dst) {
        bindFb1(att);
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), inCh);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, inTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
        gl.viewport(0, 0, wN, outCh / 4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        bindFb2(dst);
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), actVal);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, att[0]);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, att[1]);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, att[2]);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, att[3]);
        gl.viewport(0, 0, wN, outCh);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      drawConvPass(inputTex, inC, srcC1, outC, 2, attA, matX1);
      bindFb2(atlas0);
      gl.useProgram(state.matrixToAtlas);
      gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, matX1);
      gl.viewport(0, 0, pixW, atlasH);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      drawConvPass(inputTex, inC, srcC2, outC, 2, attA, matX2);

      let curAtlas = atlas0;
      let nxtAtlas = atlas1;
      for (let stage = 0; stage < 3; stage += 1) {
        const off = 11 + stage * 6;
        const b3w = P[off];
        const b3s = P[off + 1];
        const b3b = P[off + 2];
        const b1w = P[off + 3];
        const b1s = P[off + 4];
        const b1b = P[off + 5];
        const src3 = getWeights3(
          `k3:${b3w}:${b3s}:${b3b}:${outC}:${outC}`,
          b3w,
          b3s,
          b3b,
          outC,
          outC,
        );
        const src1 = getWeightsGen(
          `kg:${b1w}:${b1s}:${b1b}:${outC}:${outC}:1:1`,
          b1w,
          b1s,
          b1b,
          outC,
          outC,
          1,
          1,
        );
        bindFb1(attA);
        gl.useProgram(state.conv3);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uOutW'), inW);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uStride'), 1);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCG'), outC / 4);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uM'), outC);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCGOffset'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src3.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, curAtlas);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src3.sbTex);
        gl.viewport(0, 0, wN, outC / 4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        bindFb1(attB);
        gl.useProgram(state.convGen);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uInH'), inH);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutW'), inW);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uOutStart'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uStrideW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadH'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPadW'), 0);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilH'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uDilW'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uTaps'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uKw'), 1);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCG'), outC / 4);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uM'), outC);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.convGen, 'uCGOffset'), 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src1.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, curAtlas);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src1.sbTex);
        gl.viewport(0, 0, wN, outC / 4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        if (stage < 2) {
          bindFb2(nxtAtlas);
          gl.useProgram(state.packSumAtlas);
          gl.uniform1i(uniformLocation(gl, state.packSumAtlas, 'uPixRows'), pixRows);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, attA[0]);
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_2D, attA[1]);
          gl.activeTexture(gl.TEXTURE2);
          gl.bindTexture(gl.TEXTURE_2D, attA[2]);
          gl.activeTexture(gl.TEXTURE3);
          gl.bindTexture(gl.TEXTURE_2D, attA[3]);
          gl.activeTexture(gl.TEXTURE4);
          gl.bindTexture(gl.TEXTURE_2D, attB[0]);
          gl.activeTexture(gl.TEXTURE5);
          gl.bindTexture(gl.TEXTURE_2D, attB[1]);
          gl.activeTexture(gl.TEXTURE6);
          gl.bindTexture(gl.TEXTURE_2D, attB[2]);
          gl.activeTexture(gl.TEXTURE7);
          gl.bindTexture(gl.TEXTURE_2D, attB[3]);
          gl.viewport(0, 0, pixW, atlasH);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
          const tmp = curAtlas;
          curAtlas = nxtAtlas;
          nxtAtlas = tmp;
        } else {
          bindFb2(matOut);
          gl.useProgram(state.packSumAdd);
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, attA[0]);
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_2D, attA[1]);
          gl.activeTexture(gl.TEXTURE2);
          gl.bindTexture(gl.TEXTURE_2D, attA[2]);
          gl.activeTexture(gl.TEXTURE3);
          gl.bindTexture(gl.TEXTURE_2D, attA[3]);
          gl.activeTexture(gl.TEXTURE4);
          gl.bindTexture(gl.TEXTURE_2D, attB[0]);
          gl.activeTexture(gl.TEXTURE5);
          gl.bindTexture(gl.TEXTURE_2D, attB[1]);
          gl.activeTexture(gl.TEXTURE6);
          gl.bindTexture(gl.TEXTURE_2D, attB[2]);
          gl.activeTexture(gl.TEXTURE7);
          gl.bindTexture(gl.TEXTURE_2D, attB[3]);
          gl.activeTexture(gl.TEXTURE8);
          gl.bindTexture(gl.TEXTURE_2D, matX2);
          gl.viewport(0, 0, wN, outC);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
        }
      }
      const outPtr = P[29];
      let finalTex = matOut;
      let finalC = outC;
      let skipFinal = false;
      if (projW) {
        if (projOutC % 4 !== 0) throw new Error('csp-proj-bad-args');
        const projCG = projOutC / 4;
        const srcProj = getWeights(
          `${projW}:${projS}:${projB}:${outC}:${projOutC}`,
          projW,
          projS,
          projB,
          outC,
          projOutC,
        );
        attProj = [
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
          acquireTarget(wN, projCG),
        ];
        bindFb1(attProj);
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), outC);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, matOut);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, srcProj.sbTex);
        gl.viewport(0, 0, wN, projCG);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        projMat = acquireTarget(wN, projOutC);
        bindFb2(projMat);
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), 0);
        for (let i = 0; i < 4; i += 1) {
          gl.activeTexture(gl.TEXTURE0 + i);
          gl.bindTexture(gl.TEXTURE_2D, attProj[i]);
        }
        gl.viewport(0, 0, wN, projOutC);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
        finalTex = projMat;
        finalC = projOutC;
        if (rawHold && rawHandleOutPtr) {
          const handle = state.pinSeq + 1;
          state.pinSeq = handle;
          state.pinned.set(handle, {
            tex: matOut,
            tokens: spatial,
            cols: outC,
            matrixW: wN,
            matrixC: outC,
            pool: [wN, outC],
          });
          new Int32Array(state.memory.buffer, rawHandleOutPtr, 1)[0] = handle;
          if (rawOutPtr) {
            readMatrixOut(matOut, wN, outC, spatial, rawOutPtr);
          }
          matOut = null;
        } else if (rawOutPtr) {
          readMatrixOut(matOut, wN, outC, spatial, rawOutPtr);
        }
      } else if (rawHold && rawHandleOutPtr) {
        const handle = state.pinSeq + 1;
        state.pinSeq = handle;
        state.pinned.set(handle, {
          tex: matOut,
          tokens: spatial,
          cols: outC,
          matrixW: wN,
          matrixC: outC,
          pool: [wN, outC],
        });
        new Int32Array(state.memory.buffer, rawHandleOutPtr, 1)[0] = handle;
        matOut = null;
        skipFinal = true;
      }
      if (!skipFinal) {
        readMatrixOut(finalTex, wN, finalC, spatial, outPtr);
      }
      state.stats.ok += 1;
      state.stats.okC += 1;
      state.stats.msC += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (inputIsTarget) {
        releaseTarget(wN, inC, inputTex);
      } else {
        releaseInput(wN, inC, inputTex);
      }
      if (attA) {
        for (const tex of attA) releaseTarget(wN, outC / 4, tex);
      }
      if (attB) {
        for (const tex of attB) releaseTarget(wN, outC / 4, tex);
      }
      if (matX1) releaseTarget(wN, outC, matX1);
      if (matX2) releaseTarget(wN, outC, matX2);
      if (matOut) releaseTarget(wN, outC, matOut);
      if (atlas0) releaseTarget(pixW, atlasH, atlas0);
      if (atlas1) releaseTarget(pixW, atlasH, atlas1);
      if (attProj) {
        for (const tex of attProj) releaseTarget(wN, projOutC / 4, tex);
      }
      if (projMat) releaseTarget(wN, projOutC, projMat);
    }
  }

  function runConv1x1Pair(
    inputPtr,
    inC,
    spatial,
    w1Ptr,
    s1Ptr,
    b1Ptr,
    midC,
    w2Ptr,
    s2Ptr,
    b2Ptr,
    outC,
    outPtr,
    act1,
    act2,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (
      inC % 4 !== 0 ||
      midC % 4 !== 0 ||
      outC % 4 !== 0 ||
      inC <= 0 ||
      midC <= 0 ||
      outC <= 0 ||
      spatial <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const wN = Math.ceil(spatial / 4);
    const padded = wN * 4;
    if (
      wN > state.maxTex ||
      outC > state.maxTex ||
      midC > state.maxTex ||
      inC > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-pair wN=${wN}`;
      return 0;
    }
    const key1 = `${w1Ptr}:${s1Ptr}:${b1Ptr}:${inC}:${midC}`;
    const key2 = `${w2Ptr}:${s2Ptr}:${b2Ptr}:${midC}:${outC}`;
    let inputTex = null;
    let attA = null;
    let midTex = null;
    let attB = null;
    let outTex = null;
    try {
      const src1 = getWeights(key1, w1Ptr, s1Ptr, b1Ptr, inC, midC);
      const src2 = getWeights(key2, w2Ptr, s2Ptr, b2Ptr, midC, outC);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * spatial);
      let inputData = inputView;
      if (padded !== spatial) {
        inputData = acquireTmp(inC * padded);
        for (let c = 0; c < inC; c += 1) {
          inputData.set(
            inputView.subarray(c * spatial, (c + 1) * spatial),
            c * padded,
          );
        }
      }
      inputTex = acquireInput(wN, inC, inputData);
      attA = [
        acquireTarget(wN, midC / 4),
        acquireTarget(wN, midC / 4),
        acquireTarget(wN, midC / 4),
        acquireTarget(wN, midC / 4),
      ];
      midTex = acquireTarget(wN, midC);
      attB = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      outTex = acquireTarget(wN, outC);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      function pass(inTex, inCh, src, outCh, actVal, att, dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          throw new Error('framebuffer-incomplete-pair-a');
        }
        gl.useProgram(state.conv);
        gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), inCh);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, src.wTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, inTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
        gl.viewport(0, 0, wN, outCh / 4);
        gl.drawArrays(gl.TRIANGLES, 0, 3);

        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          throw new Error('framebuffer-incomplete-pair-b');
        }
        state.fboChecked = true;
        gl.useProgram(state.pack);
        gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), actVal || 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, att[0]);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, att[1]);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, att[2]);
        gl.activeTexture(gl.TEXTURE3);
        gl.bindTexture(gl.TEXTURE_2D, att[3]);
        gl.viewport(0, 0, wN, outCh);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }

      pass(inputTex, inC, src1, midC, act1, attA, midTex);
      pass(midTex, midC, src2, outC, act2, attB, outTex);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outView = new Float32Array(state.memory.buffer, outPtr, outC * spatial);
      if (padded === spatial) {
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
      } else {
        const tmp = acquireTmp(outC * padded);
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
        for (let oc = 0; oc < outC; oc += 1) {
          outView.set(tmp.subarray(oc * padded, oc * padded + spatial), oc * spatial);
        }
      }
      state.stats.ok += 1;
      state.stats.okP += 1;
      state.stats.msP += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(wN, inC, inputTex);
      if (attA) {
        for (const tex of attA) releaseTarget(wN, midC / 4, tex);
      }
      if (midTex) releaseTarget(wN, midC, midTex);
      if (attB) {
        for (const tex of attB) releaseTarget(wN, outC / 4, tex);
      }
      if (outTex) releaseTarget(wN, outC, outTex);
    }
  }

  // The conv hook needs to read back before deleting outTex/fb2, so expose
  // a combined function used by the wasm import instead of conv1x1.
  function runUpsample2x(inputHandle, inC, inH, inW, handleOutPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!inputHandle || !handleOutPtr || inC <= 0 || inC % 4 !== 0 || inH <= 0 || inW <= 0) {
      state.stats.fallback += 1;
      return 0;
    }
    const inPix = inH * inW;
    const wN = Math.ceil(inPix / 4);
    const pin = state.pinned.get(inputHandle);
    if (!pin || pin.matrixW !== wN || pin.matrixC !== inC) {
      state.stats.fallback += 1;
      return 0;
    }
    const outW = inW * 2;
    const outWn = inPix;
    if (outWn > state.maxTex || inC > state.maxTex) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-upsample d=${inC}x${inPix}`;
      return 0;
    }
    const gl = state.gl;
    let outTex = null;
    try {
      outTex = acquireTarget(outWn, inC);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-upsample');
        }
        state.fboChecked = true;
      }
      gl.useProgram(state.upsample2x);
      gl.uniform1i(uniformLocation(gl, state.upsample2x, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.upsample2x, 'uOutW'), outW);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, pin.tex);
      gl.viewport(0, 0, outWn, inC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      const handle = state.pinSeq + 1;
      state.pinSeq = handle;
      state.pinned.set(handle, {
        tex: outTex,
        tokens: inPix * 4,
        cols: inC,
        matrixW: outWn,
        matrixC: inC,
        pool: [outWn, inC],
      });
      new Int32Array(state.memory.buffer, handleOutPtr, 1)[0] = handle;
      outTex = null;
      state.stats.ok += 1;
      state.stats.okU += 1;
      state.stats.msU += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (outTex) releaseTarget(outWn, inC, outTex);
    }
  }

  function readPinned(handle, outPtr) {
    if (!state.memory || !handle || !outPtr) return 0;
    const entry = state.pinned.get(handle);
    if (!entry || !entry.tex || !entry.tokens || !entry.cols) return 0;
    if (!state.gl) return 0;
    try {
      readMatrixOut(entry.tex, entry.matrixW, entry.matrixC, entry.tokens, outPtr);
      return 1;
    } catch (error) {
      return 0;
    }
  }

  function runConv(
    inputPtr,
    inC,
    spatial,
    weightsPtr,
    scalesPtr,
    biasPtr,
    outC,
    outPtr,
    act,
    inputHandle,
    holdOut,
    handleOutPtr,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (inC % 4 !== 0 || outC % 4 !== 0 || inC <= 0 || outC <= 0 || spatial <= 0) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const wN = Math.ceil(spatial / 4);
    const padded = wN * 4;
    if (wN > state.maxTex || outC > state.maxTex || inC > state.maxTex) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit ${wN}x${inC} -> ${outC}`;
      return 0;
    }
    const key = `${weightsPtr}:${scalesPtr}:${biasPtr}:${inC}:${outC}`;
    let inputPin = null;
    if (inputHandle) {
      const pin = state.pinned.get(inputHandle);
      if (!pin || pin.matrixW !== wN || pin.matrixC !== inC) {
        state.stats.fallback += 1;
        return 0;
      }
      inputPin = pin;
    }
    let inputTex = null;
    let inputFromPin = false;
    let att = null;
    let outTex = null;
    let fb1 = null;
    let fb2 = null;
    try {
      const source = getWeights(key, weightsPtr, scalesPtr, biasPtr, inC, outC);
      if (inputPin) {
        inputTex = inputPin.tex;
        inputFromPin = true;
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * spatial);
        let inputData = inputView;
        if (padded !== spatial) {
          inputData = acquireTmp(inC * padded);
          for (let c = 0; c < inC; c += 1) {
            inputData.set(
              inputView.subarray(c * spatial, (c + 1) * spatial),
              c * padded,
            );
          }
        }
        inputTex = acquireInput(wN, inC, inputData);
      }
      att = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      outTex = acquireTarget(wN, outC);
      fb1 = state.fb1;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb1);
      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          att[i],
          0,
        );
      }
      gl.drawBuffers([
        gl.COLOR_ATTACHMENT0,
        gl.COLOR_ATTACHMENT1,
        gl.COLOR_ATTACHMENT2,
        gl.COLOR_ATTACHMENT3,
      ]);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-1';
        return 0;
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.useProgram(state.conv);
      gl.uniform1i(uniformLocation(gl, state.conv, 'uK'), inC);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, source.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
      gl.bindVertexArray(state.vao);
      gl.viewport(0, 0, wN, outC / 4);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      fb2 = state.fb2;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-2';
        return 0;
      }
      state.fboChecked = true;
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), act || 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, att[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, att[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, att[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, att[3]);
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      if (holdOut && handleOutPtr) {
        const handle = state.pinSeq + 1;
        state.pinSeq = handle;
        state.pinned.set(handle, {
          tex: outTex,
          tokens: spatial,
          cols: outC,
          matrixW: wN,
          matrixC: outC,
          pool: [wN, outC],
        });
        new Int32Array(state.memory.buffer, handleOutPtr, 1)[0] = handle;
        outTex = null;
      }
      if (outPtr) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        const outView = new Float32Array(state.memory.buffer, outPtr, outC * spatial);
        if (padded === spatial) {
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
        } else {
          const tmp = acquireTmp(outC * padded);
          gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
          for (let oc = 0; oc < outC; oc += 1) {
            outView.set(
              tmp.subarray(oc * padded, oc * padded + spatial),
              oc * spatial,
            );
          }
        }
      }
      state.stats.ok += 1;
      state.stats.ok1 += 1;
      state.stats.ms1 += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (!inputFromPin) releaseInput(wN, inC, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(wN, outC / 4, tex);
      }
      releaseTarget(wN, outC, outTex);
    }
  }

  function runConv3(
    inputPtr,
    inC,
    inH,
    inW,
    weightsPtr,
    scalesPtr,
    biasPtr,
    outC,
    stride,
    outH,
    outW,
    outPtr,
    act,
    inputHandle,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const inPix = inH * inW;
    const outPix = outH * outW;
    if (
      inC % 4 !== 0 ||
      outC % 4 !== 0 ||
      inC <= 0 ||
      outC <= 0 ||
      inPix <= 0 ||
      outPix <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    if (state.maxTex < 2048) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const inCG = inC / 4;
    const pixW = 2048;
    const pixRows = Math.ceil(inPix / pixW);
    const atlasH = pixRows * inCG;
    const wN = Math.ceil(outPix / 4);
    const outPadded = wN * 4;
    if (wN > state.maxTex || outC > state.maxTex || atlasH > state.maxTex || 9 * outC > state.maxTex) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit3 atlasH=${atlasH} wN=${wN}`;
      return 0;
    }
    const key = `k3:${weightsPtr}:${scalesPtr}:${biasPtr}:${inC}:${outC}`;
    let inputPin = null;
    if (inputHandle) {
      const pin = state.pinned.get(inputHandle);
      if (
        !pin ||
        pin.matrixW !== Math.ceil(inPix / 4) ||
        pin.matrixC !== inC
      ) {
        state.stats.fallback += 1;
        return 0;
      }
      inputPin = pin;
    }
    let inputTex = null;
    let inputFromPin = false;
    let att = null;
    let outTex = null;
    let fb1 = null;
    let fb2 = null;
    try {
      const source = getWeights3(key, weightsPtr, scalesPtr, biasPtr, inC, outC);
      if (inputPin) {
        inputTex = acquireTarget(pixW, atlasH);
        inputFromPin = true;
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          inputTex,
          0,
        );
        gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
        if (
          !state.fboChecked &&
          gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
        ) {
          throw new Error('framebuffer-incomplete-3-pin');
        }
        gl.useProgram(state.matrixToAtlas);
        gl.uniform1i(uniformLocation(gl, state.matrixToAtlas, 'uPixRows'), pixRows);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, inputPin.tex);
        gl.viewport(0, 0, pixW, atlasH);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      } else {
        const atlasLen = pixW * atlasH * 4;
        let atlas;
        const atlasPtr =
          state.exports && state.exports.tl_pack_atlas_nchw
            ? state.exports.tl_pack_atlas_nchw(inputPtr, inC, inPix, pixW, pixRows, inCG)
            : 0;
        if (atlasPtr) {
          atlas = new Float32Array(state.memory.buffer, atlasPtr, atlasLen);
        } else {
          const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
          atlas = state.atlasPool.get(atlasLen);
          if (!atlas) {
            atlas = new Float32Array(atlasLen);
            state.atlasPool.set(atlasLen, atlas);
          }
          for (let cg = 0; cg < inCG; cg += 1) {
            const c0 = cg * 4 * inPix;
            const c1 = c0 + inPix;
            const c2 = c1 + inPix;
            const c3 = c2 + inPix;
            const base = cg * pixRows * pixW * 4;
            for (let p = 0; p < inPix; p += 1) {
              const o = base + p * 4;
              atlas[o] = inputView[c0 + p];
              atlas[o + 1] = inputView[c1 + p];
              atlas[o + 2] = inputView[c2 + p];
              atlas[o + 3] = inputView[c3 + p];
            }
          }
        }
        inputTex = acquireInput(pixW, atlasH, atlas);
      }
      att = [
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
        acquireTarget(wN, outC / 4),
      ];
      outTex = acquireTarget(wN, outC);
      fb1 = state.fb1;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb1);
      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          att[i],
          0,
        );
      }
      gl.drawBuffers([
        gl.COLOR_ATTACHMENT0,
        gl.COLOR_ATTACHMENT1,
        gl.COLOR_ATTACHMENT2,
        gl.COLOR_ATTACHMENT3,
      ]);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-3a';
        return 0;
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.useProgram(state.conv3);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uInW'), inW);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uInH'), inH);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uOutW'), outW);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uStride'), stride);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uM'), outC);
      gl.uniform1i(uniformLocation(gl, state.conv3, 'uPixRows'), pixRows);
        gl.uniform1i(uniformLocation(gl, state.conv3, 'uCGOffset'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, source.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
      gl.bindVertexArray(state.vao);
      gl.viewport(0, 0, wN, outC / 4);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      fb2 = state.fb2;
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-3b';
        return 0;
      }
      state.fboChecked = true;
      gl.useProgram(state.pack);
      gl.uniform1i(uniformLocation(gl, state.pack, 'uAct'), act || 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, att[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, att[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, att[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, att[3]);
      gl.viewport(0, 0, wN, outC);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb2);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outView = new Float32Array(state.memory.buffer, outPtr, outC * outPix);
      if (outPadded === outPix) {
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, outView);
      } else {
        const tmp = acquireTmp(outC * outPadded);
        gl.readPixels(0, 0, wN, outC, gl.RGBA, gl.FLOAT, tmp);
        for (let oc = 0; oc < outC; oc += 1) {
          outView.set(
            tmp.subarray(oc * outPadded, oc * outPadded + outPix),
            oc * outPix,
          );
        }
      }
      state.stats.ok += 1;
      state.stats.ok3 += 1;
      state.stats.ms3 += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (inputFromPin) {
        releaseTarget(pixW, atlasH, inputTex);
      } else {
        releaseInput(pixW, atlasH, inputTex);
      }
      if (att) {
        for (const tex of att) releaseTarget(wN, outC / 4, tex);
      }
      releaseTarget(wN, outC, outTex);
    }
  }



  function runMlp(
    inputPtr,
    tokens,
    fc1w,
    fc1s,
    fc1b,
    fc2w,
    fc2s,
    fc2b,
    inC,
    hidden,
    outC,
    outPtr,
    act,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (
      tokens <= 0 ||
      inC <= 0 ||
      hidden <= 0 ||
      outC <= 0 ||
      hidden % 4 !== 0 ||
      outC % 4 !== 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const inCG = Math.ceil(inC / 4);
    const padInC = inCG * 4;
    const paddedIn = padInC !== inC;
    const hidCG = hidden / 4;
    const outCG = outC / 4;
    if (
      state.maxTex < 2048 ||
      inCG > state.maxTex ||
      hidCG > state.maxTex ||
      outCG > state.maxTex ||
      tokens > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-mlp t=${tokens}`;
      return 0;
    }
    const gl = state.gl;
    let inputTex = null;
    let midTex = null;
    let outTex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      const src1 = paddedIn
        ? getPaddedWeights(
            `mpad:${fc1w}:${fc1s}:${fc1b}:${inC}:${hidden}`,
            fc1w,
            fc1s,
            fc1b,
            inC,
            hidden,
          )
        : getWeights(
            `${fc1w}:${fc1s}:${fc1b}:${inC}:${hidden}`,
            fc1w,
            fc1s,
            fc1b,
            inC,
            hidden,
          );
      const src2 = getWeights(
        `${fc2w}:${fc2s}:${fc2b}:${hidden}:${outC}`,
        fc2w,
        fc2s,
        fc2b,
        hidden,
        outC,
      );
      let inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * inC);
      if (paddedIn) {
        const paddedView = new Float32Array(tokens * padInC);
        for (let t = 0; t < tokens; t += 1) {
          paddedView.set(inputView.subarray(t * inC, (t + 1) * inC), t * padInC);
        }
        inputView = paddedView;
      }
      inputTex = acquireInput(inCG, tokens, inputView);
      midTex = acquireTarget(hidCG, tokens);
      outTex = acquireTarget(outCG, tokens);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      gl.useProgram(state.attProj);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        midTex,
        0,
      );
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-mlp');
        }
        state.fboChecked = true;
      }
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), act);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, src1.wTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, src1.sbTex);
      gl.viewport(0, 0, hidCG, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), hidCG);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, midTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, src2.wTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, src2.sbTex);
      gl.viewport(0, 0, outCG, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      const outView = new Float32Array(state.memory.buffer, outPtr, tokens * outC);
      gl.readPixels(0, 0, outCG, tokens, gl.RGBA, gl.FLOAT, outView);
      state.stats.ok += 1;
      state.stats.okM += 1;
      state.stats.msM += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(inCG, tokens, inputTex);
      if (midTex) releaseTarget(hidCG, tokens, midTex);
      if (outTex) releaseTarget(outCG, tokens, outTex);
    }
  }

  function runLinearPair(paramsPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 13);
    const inputPtr = P[0];
    const tokens = P[1];
    const w1 = P[2];
    const s1 = P[3];
    const b1 = P[4];
    const rows1 = P[5];
    const cols = P[6];
    const w2 = P[7];
    const s2 = P[8];
    const b2 = P[9];
    const rows2 = P[10];
    const out1Ptr = P[11];
    const out2Ptr = P[12];
    if (
      tokens <= 0 ||
      cols <= 0 ||
      cols % 4 !== 0 ||
      rows1 <= 0 ||
      rows2 <= 0 ||
      rows1 % 4 !== 0 ||
      rows2 % 4 !== 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const inCG = cols / 4;
    const og1 = rows1 / 4;
    const og2 = rows2 / 4;
    if (
      state.maxTex < 2048 ||
      inCG > state.maxTex ||
      tokens > state.maxTex ||
      og1 > state.maxTex ||
      og2 > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-linear-pair t=${tokens}`;
      return 0;
    }
    const gl = state.gl;
    let inputTex = null;
    let out1Tex = null;
    let out2Tex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      const src1 = getWeights(`${w1}:${s1}:${b1}:${cols}:${rows1}`, w1, s1, b1, cols, rows1);
      const src2 = getWeights(`${w2}:${s2}:${b2}:${cols}:${rows2}`, w2, s2, b2, cols, rows2);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
      inputTex = acquireInput(inCG, tokens, inputView);
      out1Tex = acquireTarget(og1, tokens);
      out2Tex = acquireTarget(og2, tokens);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      gl.useProgram(state.attProj);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), 0);
      function drawOne(src, rows, dst) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        if (!state.fboChecked) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-linear-pair');
          }
          state.fboChecked = true;
        }
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, inputTex);
        gl.activeTexture(gl.TEXTURE1);
        gl.bindTexture(gl.TEXTURE_2D, src.wTex);
        gl.activeTexture(gl.TEXTURE2);
        gl.bindTexture(gl.TEXTURE_2D, src.sbTex);
        gl.viewport(0, 0, rows / 4, tokens);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      drawOne(src1, rows1, out1Tex);
      drawOne(src2, rows2, out2Tex);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        out2Tex,
        0,
      );
      gl.readPixels(
        0,
        0,
        og2,
        tokens,
        gl.RGBA,
        gl.FLOAT,
        new Float32Array(state.memory.buffer, out2Ptr, tokens * rows2),
      );
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        out1Tex,
        0,
      );
      gl.readPixels(
        0,
        0,
        og1,
        tokens,
        gl.RGBA,
        gl.FLOAT,
        new Float32Array(state.memory.buffer, out1Ptr, tokens * rows1),
      );
      state.stats.ok += 1;
      state.stats.okL += 1;
      state.stats.msL += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(inCG, tokens, inputTex);
      if (out1Tex) releaseTarget(og1, tokens, out1Tex);
      if (out2Tex) releaseTarget(og2, tokens, out2Tex);
    }
  }

  function runLinearDirect(
    inputPtr,
    tokens,
    weightsPtr,
    scalesPtr,
    biasPtr,
    rows,
    cols,
    outPtr,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (tokens <= 0 || rows <= 0 || cols <= 0 || cols % 4 !== 0) {
      state.stats.fallback += 1;
      return 0;
    }
    const inCG = cols / 4;
    const rowsPad = (rows + 3) & ~3;
    const outCG = rowsPad / 4;
    if (
      state.maxTex < 2048 ||
      inCG > state.maxTex ||
      tokens > state.maxTex ||
      outCG > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-linear-direct t=${tokens} c=${cols}`;
      return 0;
    }
    const gl = state.gl;
    const key = `direct:${weightsPtr}:${scalesPtr}:${biasPtr}:${cols}:${rows}:${rowsPad}`;
    let inputTex = null;
    let outTex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      let entry;
      if (rowsPad === rows) {
        entry = getWeights(
          `${weightsPtr}:${scalesPtr}:${biasPtr}:${cols}:${rows}`,
          weightsPtr,
          scalesPtr,
          biasPtr,
          cols,
          rows,
        );
      } else {
        entry = state.weightCache.get(key);
      }
      if (!entry) {
        const memory = state.memory;
        let data;
        if (rowsPad === rows) {
          data = new Int8Array(memory.buffer, weightsPtr, rows * cols);
        } else {
          data = new Int8Array(rowsPad * cols);
          const src = new Int8Array(memory.buffer, weightsPtr, rows * cols);
          for (let oc = 0; oc < rows; oc += 1) {
            data.set(src.subarray(oc * cols, (oc + 1) * cols), oc * cols);
          }
        }
        const wTex = makeTexture(
          gl,
          gl.RGBA8I,
          inCG,
          rowsPad,
          gl.RGBA_INTEGER,
          gl.BYTE,
          data,
        );
        const scales = new Float32Array(memory.buffer, scalesPtr, rows);
        const bias = new Float32Array(memory.buffer, biasPtr, rows);
        const sb = new Float32Array(rowsPad * 2);
        for (let i = 0; i < rows; i += 1) {
          sb[i * 2] = scales[i];
          sb[i * 2 + 1] = bias[i];
        }
        const sbTex = makeTexture(gl, gl.RG32F, rowsPad, 1, gl.RG, gl.FLOAT, sb);
        entry = { wTex, sbTex };
        state.weightCache.set(key, entry);
      }
      const inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
      inputTex = acquireInput(inCG, tokens, inputView);
      outTex = acquireTarget(outCG, tokens);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.drawBuffers([gl.COLOR_ATTACHMENT0]);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-linear-direct');
        }
        state.fboChecked = true;
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.useProgram(state.attProj);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uInCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.attProj, 'uAct'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, entry.wTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, entry.sbTex);
      gl.viewport(0, 0, outCG, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      const outView = new Float32Array(state.memory.buffer, outPtr, tokens * rows);
      if (rowsPad === rows) {
        gl.readPixels(0, 0, outCG, tokens, gl.RGBA, gl.FLOAT, outView);
      } else {
        const tmp = acquireTmp(tokens * rowsPad);
        gl.readPixels(0, 0, outCG, tokens, gl.RGBA, gl.FLOAT, tmp);
        for (let t = 0; t < tokens; t += 1) {
          outView.set(
            tmp.subarray(t * rowsPad, t * rowsPad + rows),
            t * rows,
          );
        }
      }
      state.stats.ok += 1;
      state.stats.okL += 1;
      state.stats.msL += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(inCG, tokens, inputTex);
      if (outTex) releaseTarget(outCG, tokens, outTex);
    }
  }

  function runLinear(inputPtr, tokens, weightsPtr, scalesPtr, biasPtr, rows, cols, outPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (
      rows % 4 !== 0 ||
      cols % 4 !== 0 ||
      rows <= 0 ||
      cols <= 0 ||
      tokens <= 0
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const inCG = cols / 4;
    const pixW = 2048;
    const pixRows = Math.ceil(tokens / pixW);
    const atlasH = pixRows * inCG;
    const tokenGroups = Math.ceil(tokens / 4);
    const ocGroups = rows / 4;
    const outW = rows / 4;
    if (
      state.maxTex < 2048 ||
      tokenGroups > state.maxTex ||
      ocGroups > state.maxTex ||
      atlasH > state.maxTex ||
      outW > state.maxTex ||
      tokens > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `linear-texture-limit ${tokenGroups}x${ocGroups} atlasH=${atlasH}`;
      return 0;
    }
    const key = `${weightsPtr}:${scalesPtr}:${biasPtr}:${cols}:${rows}`;
    let inputTex = null;
    let att = null;
    let outTex = null;
    const prevFp32 = state.fp32;
    state.fp32 = true;
    try {
      const source = getWeights(key, weightsPtr, scalesPtr, biasPtr, cols, rows);
      const atlasLen = pixW * atlasH * 4;
      let atlas;
      const atlasPtr =
        state.exports && state.exports.tl_pack_atlas_tokens
          ? state.exports.tl_pack_atlas_tokens(
              inputPtr,
              tokens,
              cols,
              pixW,
              pixRows,
              inCG,
            )
          : 0;
      if (atlasPtr) {
        atlas = new Float32Array(state.memory.buffer, atlasPtr, atlasLen);
      } else {
        const inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
        atlas = state.atlasPool.get(atlasLen);
        if (!atlas) {
          atlas = new Float32Array(atlasLen);
          state.atlasPool.set(atlasLen, atlas);
        }
        for (let cg = 0; cg < inCG; cg += 1) {
          const cOff = cg * 4;
          const dstBase = cg * pixRows * pixW * 4;
          for (let p = 0; p < tokens; p += 1) {
            const src = p * cols + cOff;
            const dst = dstBase + p * 4;
            atlas[dst] = inputView[src];
            atlas[dst + 1] = inputView[src + 1];
            atlas[dst + 2] = inputView[src + 2];
            atlas[dst + 3] = inputView[src + 3];
          }
        }
      }
      inputTex = acquireInput(pixW, atlasH, atlas);
      att = [
        acquireTarget(tokenGroups, ocGroups),
        acquireTarget(tokenGroups, ocGroups),
        acquireTarget(tokenGroups, ocGroups),
        acquireTarget(tokenGroups, ocGroups),
      ];
      outTex = acquireTarget(outW, tokens);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
      for (let i = 0; i < 4; i += 1) {
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0 + i,
          gl.TEXTURE_2D,
          att[i],
          0,
        );
      }
      gl.drawBuffers([
        gl.COLOR_ATTACHMENT0,
        gl.COLOR_ATTACHMENT1,
        gl.COLOR_ATTACHMENT2,
        gl.COLOR_ATTACHMENT3,
      ]);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-L1';
        return 0;
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.useProgram(state.gemm);
      gl.uniform1i(uniformLocation(gl, state.gemm, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.gemm, 'uPixRows'), pixRows);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, source.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, source.sbTex);
      gl.bindVertexArray(state.vao);
      gl.viewport(0, 0, tokenGroups, ocGroups);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (
        !state.fboChecked &&
        gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE
      ) {
        state.stats.fallback += 1;
        state.lastError = 'framebuffer-incomplete-L2';
        return 0;
      }
      state.fboChecked = true;
      gl.useProgram(state.packLinear);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, att[0]);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, att[1]);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, att[2]);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, att[3]);
      gl.viewport(0, 0, outW, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outView = new Float32Array(state.memory.buffer, outPtr, tokens * rows);
      gl.readPixels(0, 0, outW, tokens, gl.RGBA, gl.FLOAT, outView);
      state.stats.ok += 1;
      state.stats.okL += 1;
      state.stats.msL += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, atlasH, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(tokenGroups, ocGroups, tex);
      }
      releaseTarget(outW, tokens, outTex);
    }
  }

  function encoderHead(
    inputPtr,
    tokens,
    cols,
    maskPtr,
    encW,
    encS,
    encB,
    encRows,
    lnW,
    lnB,
    eps,
    scW,
    scS,
    scB,
    scRows,
    scoresOutPtr,
    statesHandleOutPtr,
  ) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    if (
      tokens <= 0 ||
      cols <= 0 ||
      cols % 4 !== 0 ||
      encRows <= 0 ||
      encRows % 4 !== 0 ||
      scRows <= 0 ||
      !maskPtr ||
      !statesHandleOutPtr
    ) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const inCG = cols / 4;
    const hCG = encRows / 4;
    const tokenGroups = Math.ceil(tokens / 4);
    const scoreCG = Math.ceil(scRows / 4);
    if (
      state.maxTex < 2048 ||
      inCG > state.maxTex ||
      hCG > state.maxTex ||
      tokens > state.maxTex ||
      tokenGroups > state.maxTex ||
      scoreCG > state.maxTex
    ) {
      state.stats.fallback += 1;
      state.lastError = `texture-limit-enc-head t=${tokens}`;
      return 0;
    }
    const prevFp32 = state.fp32;
    state.fp32 = true;
    let inputTex = null;
    let maskTex = null;
    let att1 = null;
    let h1Tex = null;
    let statsTex = null;
    let normTex = null;
    let att2 = null;
    let scoreTex = null;
    let pinned = false;
    let statesPinned = false;
    try {
      const maskView = new Float32Array(state.memory.buffer, maskPtr, tokenGroups * 4);
      maskTex = makeTexture(gl, gl.RGBA32F, tokenGroups, 1, gl.RGBA, gl.FLOAT, maskView);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
      inputTex = makeTexture(gl, gl.RGBA32F, inCG, tokens, gl.RGBA, gl.FLOAT, inputView);
      const srcEnc = getWeights(
        `${encW}:${encS}:${encB}:${cols}:${encRows}`,
        encW,
        encS,
        encB,
        cols,
        encRows,
      );
      const scKey = `${scW}:${scS}:${scB}:${encRows}:${scRows}`;
      const srcScore =
        scRows % 4 === 0
          ? getWeights(scKey, scW, scS, scB, encRows, scRows)
          : getWeightsPadded(`pw:${scKey}`, scW, scS, scB, encRows, scRows);
      const lnKey = `ln:${lnW}:${lnB}:${encRows}`;
      let lnEntry = state.weightCache.get(lnKey);
      if (!lnEntry) {
        const buf = new Float32Array(encRows * 2);
        buf.set(new Float32Array(state.memory.buffer, lnW, encRows), 0);
        buf.set(new Float32Array(state.memory.buffer, lnB, encRows), encRows);
        const wTex = makeTexture(gl, gl.RGBA32F, hCG, 2, gl.RGBA, gl.FLOAT, buf);
        lnEntry = { wTex };
        state.weightCache.set(lnKey, lnEntry);
      }
      att1 = [
        acquireTarget(tokenGroups, hCG),
        acquireTarget(tokenGroups, hCG),
        acquireTarget(tokenGroups, hCG),
        acquireTarget(tokenGroups, hCG),
      ];
      h1Tex = acquireTarget(hCG, tokens);
      statsTex = acquireTarget(tokens, 1);
      normTex = acquireTarget(hCG, tokens);
      att2 = [
        acquireTarget(tokenGroups, scoreCG),
        acquireTarget(tokenGroups, scoreCG),
        acquireTarget(tokenGroups, scoreCG),
        acquireTarget(tokenGroups, scoreCG),
      ];
      scoreTex = acquireTarget(tokenGroups, 1);
      let checkedA = false;
      let checkedB = false;
      function bindFb1Att(att) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb1);
        for (let i = 0; i < 4; i += 1) {
          gl.framebufferTexture2D(
            gl.FRAMEBUFFER,
            gl.COLOR_ATTACHMENT0 + i,
            gl.TEXTURE_2D,
            att[i],
            0,
          );
        }
        gl.drawBuffers([
          gl.COLOR_ATTACHMENT0,
          gl.COLOR_ATTACHMENT1,
          gl.COLOR_ATTACHMENT2,
          gl.COLOR_ATTACHMENT3,
        ]);
        if (!state.fboChecked && !checkedA) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-enc-head-a');
          }
          checkedA = true;
        }
      }
      function bindFb2Dst(dst) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
        gl.framebufferTexture2D(
          gl.FRAMEBUFFER,
          gl.COLOR_ATTACHMENT0,
          gl.TEXTURE_2D,
          dst,
          0,
        );
        gl.readBuffer(gl.COLOR_ATTACHMENT0);
        if (!state.fboChecked && !checkedB) {
          if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
            throw new Error('framebuffer-incomplete-enc-head-b');
          }
          checkedB = true;
        }
      }
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);

      bindFb1Att(att1);
      gl.useProgram(state.gemmTm);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uCG'), inCG);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uTokens'), tokens);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uUseMask'), 1);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, srcEnc.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, srcEnc.sbTex);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, maskTex);
      gl.viewport(0, 0, tokenGroups, hCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2Dst(h1Tex);
      gl.useProgram(state.packLinear);
      for (let i = 0; i < 4; i += 1) {
        gl.activeTexture(gl.TEXTURE0 + i);
        gl.bindTexture(gl.TEXTURE_2D, att1[i]);
      }
      gl.viewport(0, 0, hCG, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2Dst(statsTex);
      gl.useProgram(state.lnStats);
      gl.uniform1i(uniformLocation(gl, state.lnStats, 'uCG'), hCG);
      gl.uniform1f(uniformLocation(gl, state.lnStats, 'uEps'), eps);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, h1Tex);
      gl.viewport(0, 0, tokens, 1);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2Dst(normTex);
      gl.useProgram(state.lnNorm);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, h1Tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, statsTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, lnEntry.wTex);
      gl.viewport(0, 0, hCG, tokens);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb1Att(att2);
      gl.useProgram(state.gemmTm);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uCG'), hCG);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uTokens'), tokens);
      gl.uniform1i(uniformLocation(gl, state.gemmTm, 'uUseMask'), 0);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, srcScore.wTex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, normTex);
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, srcScore.sbTex);
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, inputTex);
      gl.viewport(0, 0, tokenGroups, scoreCG);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      bindFb2Dst(scoreTex);
      gl.useProgram(state.scoreMax);
      gl.uniform1i(uniformLocation(gl, state.scoreMax, 'uRows'), scRows);
      for (let i = 0; i < 4; i += 1) {
        gl.activeTexture(gl.TEXTURE0 + i);
        gl.bindTexture(gl.TEXTURE_2D, att2[i]);
      }
      gl.viewport(0, 0, tokenGroups, 1);
      gl.drawArrays(gl.TRIANGLES, 0, 3);

      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const tmp = acquireTmp(tokenGroups * 4);
      gl.readPixels(0, 0, tokenGroups, 1, gl.RGBA, gl.FLOAT, tmp);
      const outView = new Float32Array(state.memory.buffer, scoresOutPtr, tokens);
      outView.set(tmp.subarray(0, tokens));

      const statesHandle = state.pinSeq + 1;
      state.pinSeq = statesHandle;
      state.pinned.set(statesHandle, { tex: inputTex, tokens, cols });
      statesPinned = true;
      new Int32Array(state.memory.buffer, statesHandleOutPtr, 1)[0] = statesHandle;
      const handle = state.pinSeq + 1;
      state.pinSeq = handle;
      state.pinned.set(handle, {
        tex: normTex,
        tokens,
        cols: encRows,
        pool: [hCG, tokens],
      });
      pinned = true;
      if (!state.fboChecked && checkedA && checkedB) state.fboChecked = true;
      state.stats.ok += 1;
      state.stats.okL += 1;
      state.stats.msL += performance.now() - t0;
      return handle;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (maskTex) gl.deleteTexture(maskTex);
      if (inputTex && !statesPinned) gl.deleteTexture(inputTex);
      if (att1) {
        for (const tex of att1) releaseTarget(tokenGroups, hCG, tex);
      }
      if (h1Tex) releaseTarget(hCG, tokens, h1Tex);
      if (statsTex) releaseTarget(tokens, 1, statsTex);
      if (normTex && !pinned) releaseTarget(hCG, tokens, normTex);
      if (att2) {
        for (const tex of att2) releaseTarget(tokenGroups, scoreCG, tex);
      }
      if (scoreTex) releaseTarget(tokenGroups, 1, scoreTex);
    }
  }

  function gatherRows(handle, indicesPtr, count, outPtr) {
    state.stats.calls += 1;
    const t0 = performance.now();
    if (!state.enabled && !init()) {
      state.stats.fallback += 1;
      return 0;
    }
    if (!state.memory) {
      state.stats.fallback += 1;
      return 0;
    }
    const entry = state.pinned.get(handle);
    if (!entry || count <= 0 || count > state.maxTex || entry.cols % 4 !== 0) {
      state.stats.fallback += 1;
      return 0;
    }
    const gl = state.gl;
    const cg = entry.cols / 4;
    if (cg > state.maxTex) {
      state.stats.fallback += 1;
      return 0;
    }
    const idxGroups = Math.ceil(count / 4);
    const prevFp32 = state.fp32;
    state.fp32 = true;
    let idxTex = null;
    let outTex = null;
    try {
      const srcIdx = new Uint32Array(state.memory.buffer, indicesPtr, count);
      const idxData = new Float32Array(idxGroups * 4);
      for (let i = 0; i < count; i += 1) idxData[i] = srcIdx[i];
      idxTex = makeTexture(gl, gl.RGBA32F, idxGroups, 1, gl.RGBA, gl.FLOAT, idxData);
      outTex = acquireTarget(cg, count);
      gl.disable(gl.BLEND);
      gl.disable(gl.DEPTH_TEST);
      gl.disable(gl.SCISSOR_TEST);
      gl.disable(gl.CULL_FACE);
      gl.colorMask(true, true, true, true);
      gl.bindVertexArray(state.vao);
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        outTex,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      if (!state.fboChecked) {
        if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
          throw new Error('framebuffer-incomplete-gather');
        }
        state.fboChecked = true;
      }
      gl.useProgram(state.gather);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, entry.tex);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, idxTex);
      gl.viewport(0, 0, cg, count);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.readPixels(
        0,
        0,
        cg,
        count,
        gl.RGBA,
        gl.FLOAT,
        new Float32Array(state.memory.buffer, outPtr, count * entry.cols),
      );
      state.stats.ok += 1;
      state.stats.okL += 1;
      state.stats.msL += performance.now() - t0;
      return 1;
    } catch (error) {
      state.enabled = false;
      state.stats.fallback += 1;
      state.stats.errors += 1;
      state.reason = String(error && error.message ? error.message : error);
      return 0;
    } finally {
      state.fp32 = prevFp32;
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (idxTex) gl.deleteTexture(idxTex);
      if (outTex) releaseTarget(cg, count, outTex);
    }
  }

  function reset() {
    if (!state.gl) {
      state.weightCache.clear();
      state.texPool.clear();
      state.inputPool.clear();
      state.atlasPool.clear();
      state.tmpPool.clear();
      state.pinned.clear();
      return;
    }
    const gl = state.gl;
    for (const entry of state.pinned.values()) {
      if (entry.tex) gl.deleteTexture(entry.tex);
    }
    state.pinned.clear();
    for (const entry of state.weightCache.values()) {
      if (entry.wTex) gl.deleteTexture(entry.wTex);
      if (entry.sbTex) gl.deleteTexture(entry.sbTex);
    }
    state.weightCache.clear();
    for (const list of state.texPool.values()) {
      for (const tex of list) gl.deleteTexture(tex);
    }
    state.texPool.clear();
    for (const list of state.inputPool.values()) {
      for (const tex of list) gl.deleteTexture(tex);
    }
    state.inputPool.clear();
    state.atlasPool.clear();
    state.tmpPool.clear();
  }

  function dispose() {
    reset();
  }

  return {
    setMemory(memory) {
      state.memory = memory;
    },
    setExports(exports) {
      state.exports = exports;
    },
    conv(
      inputPtr,
      inC,
      spatial,
      weightsPtr,
      scalesPtr,
      biasPtr,
      outC,
      outPtr,
      act,
      inputHandle,
      holdOut,
      handleOutPtr,
    ) {
      return runConv(
        inputPtr,
        inC,
        spatial,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        outPtr,
        act || 0,
        inputHandle || 0,
        holdOut || 0,
        handleOutPtr || 0,
      );
    },
    conv3x3(
      inputPtr,
      inC,
      inH,
      inW,
      weightsPtr,
      scalesPtr,
      biasPtr,
      outC,
      stride,
      outH,
      outW,
      outPtr,
      act,
      inputHandle,
    ) {
      return runConv3(
        inputPtr,
        inC,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        stride,
        outH,
        outW,
        outPtr,
        act || 0,
        inputHandle || 0,
      );
    },
    convgen(
      inputPtr,
      inC,
      inH,
      inW,
      weightsPtr,
      scalesPtr,
      biasPtr,
      outC,
      kh,
      kw,
      strideH,
      strideW,
      padH,
      padW,
      dilH,
      dilW,
      outH,
      outW,
      outPtr,
      act,
    ) {
      return runConvGen(
        inputPtr,
        inC,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        kh,
        kw,
        strideH,
        strideW,
        padH,
        padW,
        dilH,
        dilW,
        outH,
        outW,
        outPtr,
        act || 0,
      );
    },
    depthwise(
      inputPtr,
      channels,
      inH,
      inW,
      weightsPtr,
      scalesPtr,
      biasPtr,
      outC,
      kh,
      kw,
      strideH,
      strideW,
      padH,
      padW,
      dilH,
      dilW,
      outH,
      outW,
      outPtr,
      act,
    ) {
      return runDepthwise(
        inputPtr,
        channels,
        inH,
        inW,
        weightsPtr,
        scalesPtr,
        biasPtr,
        outC,
        kh,
        kw,
        strideH,
        strideW,
        padH,
        padW,
        dilH,
        dilW,
        outH,
        outW,
        outPtr,
        act || 0,
      );
    },
    selfAttention(paramsPtr) {
      return runSelfAttention(paramsPtr);
    },
    s2rClosure(adjPtr, n, outPtr) {
      return runS2rClosure(adjPtr, n, outPtr);
    },
    upsample2x(inputHandle, inC, inH, inW, handleOutPtr) {
      return runUpsample2x(inputHandle, inC, inH, inW, handleOutPtr);
    },
    readPinned(handle, outPtr) {
      return readPinned(handle, outPtr);
    },
    pinEncoderMatrix(inputPtr, tokens, cols) {
      return pinEncoderMatrix(inputPtr, tokens, cols);
    },
    unpinEncoderMatrix(handle) {
      return unpinEncoderMatrix(handle);
    },
    sampleValue(paramsPtr) {
      return runSampleValue(paramsPtr);
    },
    backboneDwBlock(paramsPtr) {
      return runBackboneDwBlock(paramsPtr);
    },
    backboneDwChain(paramsPtr) {
      return runBackboneDwChain(paramsPtr);
    },
    backboneBlock(paramsPtr) {
      return runBackboneBlock(paramsPtr);
    },
    cspBlock(paramsPtr) {
      return runCspBlock(paramsPtr);
    },
    stems(paramsPtr) {
      return runStems(paramsPtr);
    },
    linearPair(paramsPtr) {
      return runLinearPair(paramsPtr);
    },
    conv1x1Pair(
      inputPtr,
      inC,
      spatial,
      w1Ptr,
      s1Ptr,
      b1Ptr,
      midC,
      w2Ptr,
      s2Ptr,
      b2Ptr,
      outC,
      outPtr,
      act1,
      act2,
    ) {
      return runConv1x1Pair(
        inputPtr,
        inC,
        spatial,
        w1Ptr,
        s1Ptr,
        b1Ptr,
        midC,
        w2Ptr,
        s2Ptr,
        b2Ptr,
        outC,
        outPtr,
        act1 || 0,
        act2 || 0,
      );
    },
    bottleneck(
      inputPtr,
      inC,
      inH,
      inW,
      w3Ptr,
      s3Ptr,
      b3Ptr,
      w1Ptr,
      s1Ptr,
      b1Ptr,
      outC,
      outPtr,
    ) {
      return runBottleneck(
        inputPtr,
        inC,
        inH,
        inW,
        w3Ptr,
        s3Ptr,
        b3Ptr,
        w1Ptr,
        s1Ptr,
        b1Ptr,
        outC,
        outPtr,
      );
    },
    mlp(
      inputPtr,
      tokens,
      fc1w,
      fc1s,
      fc1b,
      fc2w,
      fc2s,
      fc2b,
      inC,
      hidden,
      outC,
      outPtr,
      act,
    ) {
      return runMlp(
        inputPtr,
        tokens,
        fc1w,
        fc1s,
        fc1b,
        fc2w,
        fc2s,
        fc2b,
        inC,
        hidden,
        outC,
        outPtr,
        act,
      );
    },
    linearDirect(
      inputPtr,
      tokens,
      weightsPtr,
      scalesPtr,
      biasPtr,
      rows,
      cols,
      outPtr,
    ) {
      return runLinearDirect(
        inputPtr,
        tokens,
        weightsPtr,
        scalesPtr,
        biasPtr,
        rows,
        cols,
        outPtr,
      );
    },
    linear(inputPtr, tokens, weightsPtr, scalesPtr, biasPtr, rows, cols, outPtr) {
      return runLinear(
        inputPtr,
        tokens,
        weightsPtr,
        scalesPtr,
        biasPtr,
        rows,
        cols,
        outPtr,
      );
    },
    encoderHead(
      inputPtr,
      tokens,
      cols,
      maskPtr,
      encW,
      encS,
      encB,
      encRows,
      lnW,
      lnB,
      eps,
      scW,
      scS,
      scB,
      scRows,
      scoresOutPtr,
      statesHandleOutPtr,
    ) {
      return encoderHead(
        inputPtr,
        tokens,
        cols,
        maskPtr,
        encW,
        encS,
        encB,
        encRows,
        lnW,
        lnB,
        eps,
        scW,
        scS,
        scB,
        scRows,
        scoresOutPtr,
        statesHandleOutPtr,
      );
    },
    gatherRows(handle, indicesPtr, count, outPtr) {
      return gatherRows(handle, indicesPtr, count, outPtr);
    },
    reset,
    dispose,
    get slowTransfer() {
      return firefox;
    },
    get enabled() {
      if (!state.gl && !state.disabled) init();
      return state.enabled;
    },
    get reason() {
      return state.reason;
    },
    get info() {
      return state.glInfo;
    },
    get stats() {
      return {
        ...state.stats,
        lastError: state.lastError,
        reason: state.reason,
      };
    },
  };
}
