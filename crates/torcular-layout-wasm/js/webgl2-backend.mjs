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
  const state = {
    memory: null,
    gl: null,
    enabled: false,
    disabled: false,
    reason: 'not-initialized',
    maxTex: 0,
    weightCache: new Map(),
    conv: null,
    conv3: null,
    convGen: null,
    gemm: null,
    packLinear: null,
    pack: null,
    packSumSilu: null,
    matrixToAtlas: null,
    packSumAtlas: null,
    packSumAdd: null,
    vao: null,
    glInfo: null,
    stats: { calls: 0, ok: 0, fallback: 0, errors: 0, ms1: 0, ms3: 0, msL: 0, msG: 0, msB: 0, msP: 0, msC: 0, ok1: 0, ok3: 0, okL: 0, okG: 0, okB: 0, okP: 0, okC: 0 },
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
      const packLinear = link(gl, VERT_SRC, PACK_LINEAR_SRC);
      gl.useProgram(conv);
      gl.uniform1i(gl.getUniformLocation(conv, 'uWeights'), 0);
      gl.uniform1i(gl.getUniformLocation(conv, 'uInput'), 1);
      gl.uniform1i(gl.getUniformLocation(conv, 'uScaleBias'), 2);
      gl.useProgram(conv3);
      gl.uniform1i(gl.getUniformLocation(conv3, 'uWeights'), 0);
      gl.uniform1i(gl.getUniformLocation(conv3, 'uInput'), 1);
      gl.uniform1i(gl.getUniformLocation(conv3, 'uScaleBias'), 2);
      gl.useProgram(convGen);
      gl.uniform1i(gl.getUniformLocation(convGen, 'uWeights'), 0);
      gl.uniform1i(gl.getUniformLocation(convGen, 'uInput'), 1);
      gl.uniform1i(gl.getUniformLocation(convGen, 'uScaleBias'), 2);
      gl.useProgram(gemm);
      gl.uniform1i(gl.getUniformLocation(gemm, 'uWeights'), 0);
      gl.uniform1i(gl.getUniformLocation(gemm, 'uInput'), 1);
      gl.uniform1i(gl.getUniformLocation(gemm, 'uScaleBias'), 2);
      gl.useProgram(packSumSilu);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(gl.getUniformLocation(packSumSilu, `uA${i}`), i);
        gl.uniform1i(gl.getUniformLocation(packSumSilu, `uB${i}`), i + 4);
      }
      gl.useProgram(matrixToAtlas);
      gl.uniform1i(gl.getUniformLocation(matrixToAtlas, 'uIn'), 0);
      gl.useProgram(packSumAtlas);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(gl.getUniformLocation(packSumAtlas, `uA${i}`), i);
        gl.uniform1i(gl.getUniformLocation(packSumAtlas, `uB${i}`), i + 4);
      }
      gl.useProgram(packSumAdd);
      for (let i = 0; i < 4; i += 1) {
        gl.uniform1i(gl.getUniformLocation(packSumAdd, `uA${i}`), i);
        gl.uniform1i(gl.getUniformLocation(packSumAdd, `uB${i}`), i + 4);
      }
      gl.uniform1i(gl.getUniformLocation(packSumAdd, 'uAdd'), 8);
      gl.useProgram(pack);
      gl.uniform1i(gl.getUniformLocation(pack, 'uA0'), 0);
      gl.uniform1i(gl.getUniformLocation(pack, 'uA1'), 1);
      gl.uniform1i(gl.getUniformLocation(pack, 'uA2'), 2);
      gl.uniform1i(gl.getUniformLocation(pack, 'uA3'), 3);
      gl.useProgram(packLinear);
      gl.uniform1i(gl.getUniformLocation(packLinear, 'uA0'), 0);
      gl.uniform1i(gl.getUniformLocation(packLinear, 'uA1'), 1);
      gl.uniform1i(gl.getUniformLocation(packLinear, 'uA2'), 2);
      gl.uniform1i(gl.getUniformLocation(packLinear, 'uA3'), 3);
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

  function makeTarget(gl, width, height) {
    const tex = makeTexture(gl, gl.RGBA32F, width, height, gl.RGBA, gl.FLOAT, null);
    return tex;
  }

  function acquireTarget(w, h) {
    const gl = state.gl;
    const key = `${w}x${h}`;
    let list = state.texPool.get(key);
    if (!list) {
      list = [];
      state.texPool.set(key, list);
    }
    if (list.length) return list.pop();
    return makeTarget(gl, w, h);
  }

  function releaseTarget(w, h, tex) {
    if (!tex) return;
    const key = `${w}x${h}`;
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
    const key = `${w}x${h}`;
    let list = state.inputPool.get(key);
    if (!list) {
      list = [];
      state.inputPool.set(key, list);
    }
    let tex = list.pop();
    if (!tex) {
      return makeTexture(gl, gl.RGBA32F, w, h, gl.RGBA, gl.FLOAT, data);
    }
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.FLOAT, data);
    return tex;
  }

  function releaseInput(w, h, tex) {
    if (!tex) return;
    const key = `${w}x${h}`;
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

  function getWeights3(key, weightsPtr, scalesPtr, biasPtr, inC, outC) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const src = new Int8Array(memory.buffer, weightsPtr, inC * outC * 9);
    const packed = new Int8Array(9 * outC * inC);
    for (let oc = 0; oc < outC; oc += 1) {
      const rowBase = oc * inC * 9;
      for (let ic = 0; ic < inC; ic += 1) {
        const tapBase = rowBase + ic * 9;
        for (let tap = 0; tap < 9; tap += 1) {
          packed[(tap * outC + oc) * inC + ic] = src[tapBase + tap];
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


  function getWeightsGen(key, weightsPtr, scalesPtr, biasPtr, inC, outC, kh, kw) {
    let entry = state.weightCache.get(key);
    if (entry) return entry;
    const gl = state.gl;
    const memory = state.memory;
    const taps = kh * kw;
    const inC4 = (inC + 3) & ~3;
    const outC4 = (outC + 3) & ~3;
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
    const wTex = makeTexture(
      gl,
      gl.RGBA8I,
      inC4 / 4,
      taps * outC4,
      gl.RGBA_INTEGER,
      gl.BYTE,
      packed,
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
    try {
      const source = getWeightsGen(key, weightsPtr, scalesPtr, biasPtr, inC, outC, kh, kw);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
      const atlasLen = pixW * atlasH * 4;
      let atlas = state.atlasPool.get(atlasLen);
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
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInW'), inW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInH'), inH);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutW'), outW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutStart'), start);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideH'), strideH);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideW'), strideW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadH'), padH);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadW'), padW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilH'), dilH);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilW'), dilW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uTaps'), taps);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uKw'), kw);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uCG'), inCG);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uM'), outC4);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPixRows'), pixRows);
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
        gl.uniform1i(gl.getUniformLocation(state.pack, 'uAct'), act || 0);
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
      const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
      const atlasLen = pixW * atlasH * 4;
      let atlas = state.atlasPool.get(atlasLen);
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
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInW'), inW);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInH'), inH);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uOutW'), inW);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uStride'), 1);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uCG'), inCG);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uM'), outC);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uPixRows'), pixRows);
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
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInW'), inW);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInH'), inH);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutW'), inW);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutStart'), 0);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideH'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideW'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadH'), 0);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadW'), 0);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilH'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilW'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uTaps'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uKw'), 1);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uCG'), inCG);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uM'), outC);
      gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPixRows'), pixRows);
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
    const P = new Uint32Array(state.memory.buffer, paramsPtr, 30);
    const inputPtr = P[0];
    const inC = P[1];
    const inH = P[2];
    const inW = P[3];
    const outC = P[4];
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
    let inputTex = null;
    let attA = null;
    let attB = null;
    let matX1 = null;
    let matX2 = null;
    let matOut = null;
    let atlas0 = null;
    let atlas1 = null;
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
        gl.uniform1i(gl.getUniformLocation(state.conv, 'uK'), inCh);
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
        gl.uniform1i(gl.getUniformLocation(state.pack, 'uAct'), actVal);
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
      gl.uniform1i(gl.getUniformLocation(state.matrixToAtlas, 'uPixRows'), pixRows);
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
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInW'), inW);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInH'), inH);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uOutW'), inW);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uStride'), 1);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uCG'), outC / 4);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uM'), outC);
        gl.uniform1i(gl.getUniformLocation(state.conv3, 'uPixRows'), pixRows);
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
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInW'), inW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uInH'), inH);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutW'), inW);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uOutStart'), 0);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideH'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uStrideW'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadH'), 0);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPadW'), 0);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilH'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uDilW'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uTaps'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uKw'), 1);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uCG'), outC / 4);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uM'), outC);
        gl.uniform1i(gl.getUniformLocation(state.convGen, 'uPixRows'), pixRows);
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
          gl.uniform1i(gl.getUniformLocation(state.packSumAtlas, 'uPixRows'), pixRows);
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
      gl.bindFramebuffer(gl.FRAMEBUFFER, state.fb2);
      gl.framebufferTexture2D(
        gl.FRAMEBUFFER,
        gl.COLOR_ATTACHMENT0,
        gl.TEXTURE_2D,
        matOut,
        0,
      );
      gl.readBuffer(gl.COLOR_ATTACHMENT0);
      const outPtr = P[29];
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
      releaseInput(wN, inC, inputTex);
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
        gl.uniform1i(gl.getUniformLocation(state.conv, 'uK'), inCh);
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
        gl.uniform1i(gl.getUniformLocation(state.pack, 'uAct'), actVal || 0);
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
  function runConv(inputPtr, inC, spatial, weightsPtr, scalesPtr, biasPtr, outC, outPtr, act) {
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
    let inputTex = null;
    let att = null;
    let outTex = null;
    let fb1 = null;
    let fb2 = null;
    try {
      const source = getWeights(key, weightsPtr, scalesPtr, biasPtr, inC, outC);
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
      gl.uniform1i(gl.getUniformLocation(state.conv, 'uK'), inC);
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
      gl.uniform1i(gl.getUniformLocation(state.pack, 'uAct'), act || 0);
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
      releaseInput(wN, inC, inputTex);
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
    let inputTex = null;
    let att = null;
    let outTex = null;
    let fb1 = null;
    let fb2 = null;
    try {
      const source = getWeights3(key, weightsPtr, scalesPtr, biasPtr, inC, outC);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, inC * inPix);
      const atlasLen = pixW * atlasH * 4;
      let atlas = state.atlasPool.get(atlasLen);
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
      inputTex = acquireInput(pixW, atlasH, atlas);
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
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInW'), inW);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uInH'), inH);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uOutW'), outW);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uStride'), stride);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uCG'), inCG);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uM'), outC);
      gl.uniform1i(gl.getUniformLocation(state.conv3, 'uPixRows'), pixRows);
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
      gl.uniform1i(gl.getUniformLocation(state.pack, 'uAct'), act || 0);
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
      releaseInput(pixW, atlasH, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(wN, outC / 4, tex);
      }
      releaseTarget(wN, outC, outTex);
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
    try {
      const source = getWeights(key, weightsPtr, scalesPtr, biasPtr, cols, rows);
      const inputView = new Float32Array(state.memory.buffer, inputPtr, tokens * cols);
      const atlasLen = pixW * atlasH * 4;
      let atlas = state.atlasPool.get(atlasLen);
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
      gl.uniform1i(gl.getUniformLocation(state.gemm, 'uCG'), inCG);
      gl.uniform1i(gl.getUniformLocation(state.gemm, 'uPixRows'), pixRows);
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
      gl.bindVertexArray(null);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      releaseInput(pixW, atlasH, inputTex);
      if (att) {
        for (const tex of att) releaseTarget(tokenGroups, ocGroups, tex);
      }
      releaseTarget(outW, tokens, outTex);
    }
  }

  function reset() {
    if (!state.gl) {
      state.weightCache.clear();
      state.texPool.clear();
      state.inputPool.clear();
      state.atlasPool.clear();
      state.tmpPool.clear();
      return;
    }
    const gl = state.gl;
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
    conv(inputPtr, inC, spatial, weightsPtr, scalesPtr, biasPtr, outC, outPtr, act) {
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
    cspBlock(paramsPtr) {
      return runCspBlock(paramsPtr);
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
    reset,
    dispose,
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
