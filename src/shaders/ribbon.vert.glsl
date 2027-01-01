#version 300 es
precision highp float;

// Ultra-fast analytical closed 3D lenticular cross-section shader:
// Zero hash31/vnoise loops and only 3 evalSpine calls per vertex (was 15x + 48 hashes!).
layout(location = 0) in vec2 aUV;
layout(location = 1) in float aPart;

uniform float uTime;
uniform vec2 uResolution;
uniform vec2 uPointer;           // [-1, 1]
uniform float uState;            // 0.0 disconnected, 1.0 connecting, 2.0 connected
uniform float uEnergy;           // [0.0, 1.0]
uniform float uTrafficIntensity; // [0.0, 1.0]
uniform float uPulse;            // [0.0, 1.0] shockwave from Connect Orb
uniform float uHeroMode;         // 0=glass, 1=chrome, 2=prism, 3=knot, 4=rings, 5=horizon, 6=lens, 7=mobius, 8=aurora

out vec2 vUV;
out float vAngle;
out float vPart;
out vec3 vWorldPos;
out vec3 vTangent;
out vec3 vNormal;
out vec3 vViewDir;
out float vPulseWave;
out float vCurvature;
out float vDepth;
out vec2 vClipUV;

const float PI = 3.14159265359;
const float TAU = 6.28318530718;
const float REF_ASPECT = 380.0 / 580.0;

mat3 rotX(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(1.0, 0.0, 0.0, 0.0, c, -s, 0.0, s, c);
}

mat3 rotY(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(c, 0.0, s, 0.0, 1.0, 0.0, -s, 0.0, c);
}

mat3 rotZ(float a) {
  float c = cos(a);
  float s = sin(a);
  return mat3(c, -s, 0.0, s, c, 0.0, 0.0, 0.0, 1.0);
}

float computePulseWave(vec2 xyNorm) {
  if (uPulse <= 0.001) return 0.0;
  vec2 orbCenter = vec2(0.0, -0.44);
  vec2 delta = vec2((xyNorm.x - orbCenter.x) * REF_ASPECT, xyNorm.y - orbCenter.y);
  float dist = length(delta);
  float radius = uPulse * 1.52;
  float d = (dist - radius) * 5.6;
  float ring = exp(-d * d);
  float env = smoothstep(0.0, 0.08, uPulse) * pow(max(1.0 - uPulse, 1e-4), 1.3);
  return ring * env;
}

vec3 evalSpine(float u, float part, float mode, float time, float stateAmp, float traffic, vec2 ptr) {
  // Mode 3: 3D Blown-Glass Trefoil Knot
  if (abs(mode - 3.0) < 0.5) {
    float t = u * TAU;
    vec3 k = vec3(
      sin(t) + 2.0 * sin(2.0 * t),
      cos(t) - 2.0 * cos(2.0 * t),
      -sin(3.0 * t)
    ) * 0.145;
    float breathe = 1.0 + 0.024 * sin(time * 0.7) + 0.018 * traffic * sin(time * 1.5);
    mat3 m = rotY(sin(time * 0.24) * 0.34 + ptr.x * 0.40)
           * rotX(0.18 + cos(time * 0.19) * 0.16 - ptr.y * 0.32)
           * rotZ(time * 0.09);
    return m * (k * breathe) + vec3(0.0, 0.34, 0.0);
  }

  // Mode 4: Concentric Optical Gyroscope Rings
  if (abs(mode - 4.0) < 0.5) {
    float t = u * TAU;
    float r = part < 0.5 ? 0.44 : (part < 1.5 ? 0.33 : 0.22);
    vec3 ring = vec3(cos(t) * r, sin(t) * r, 0.0);
    float ax = part < 0.5 ? (1.02 + 0.16 * sin(time * 0.26)) : (part < 1.5 ? (0.48 + time * 0.16) : (-0.72 + time * 0.22));
    float ay = part < 0.5 ? (time * 0.12) : (part < 1.5 ? (-0.36 + 0.18 * cos(time * 0.20)) : (time * -0.24));
    float az = part < 0.5 ? 0.35 : (part < 1.5 ? -0.52 : (0.18 + time * 0.10));
    mat3 m = rotY(ay + ptr.x * 0.30) * rotX(ax - ptr.y * 0.24) * rotZ(az);
    return m * ring + vec3(0.0, 0.33, 0.0);
  }

  // Mode 5: Tranquil Glass Horizon Wave
  if (abs(mode - 5.0) < 0.5) {
    float x = mix(-1.46, 1.46, u);
    float y = 0.32
      + 0.15 * sin(u * PI * 2.0 - time * 0.48)
      + 0.05 * cos(u * PI * 4.0 + time * 0.32) * stateAmp
      + ptr.y * 0.045 * sin(u * PI);
    float z = 0.18 * cos(u * PI * 2.0 - time * 0.42)
      + 0.05 * sin(u * PI * 3.0 + time * 0.26);
    x += ptr.x * 0.05;
    return vec3(x * REF_ASPECT, y, z);
  }

  // Mode 7: Seamless Mobius Glass Ribbon
  if (abs(mode - 7.0) < 0.5) {
    float t = u * TAU;
    float r = 0.33 + 0.014 * sin(time * 0.65) + 0.016 * traffic * sin(t * 2.0 - time * 1.4);
    vec3 ring = vec3(cos(t) * r, sin(t) * r, 0.055 * sin(t * 2.0 + time * 0.30));
    mat3 m = rotY(sin(time * 0.23) * 0.36 + ptr.x * 0.42)
           * rotX(0.62 + cos(time * 0.18) * 0.18 - ptr.y * 0.32)
           * rotZ(time * 0.11);
    return m * ring + vec3(0.0, 0.34, 0.0);
  }

  // Mode 8: Traffic Aurora (3 concentric sweeping glass arcs)
  if (abs(mode - 8.0) < 0.5) {
    float baseR = part < 0.5 ? 0.52 : (part < 1.5 ? 0.39 : 0.26);
    float rExpand = traffic * (part < 0.5 ? 0.090 : (part < 1.5 ? 0.068 : 0.048));
    float waveAmp = (0.018 + 0.045 * traffic) * stateAmp;
    float phase = u * PI * 3.0 - time * (0.62 + 0.58 * traffic) + part * 1.45;
    float r = baseR + rExpand + waveAmp * sin(phase);
    float span = (part < 0.5 ? 2.24 : (part < 1.5 ? 1.98 : 1.72)) + 0.18 * traffic;
    float theta = PI * 0.5 + (u - 0.5) * span;
    vec3 arc = vec3(
      cos(theta) * r,
      sin(theta) * r - 0.06,
      (0.055 + 0.055 * traffic) * sin(u * PI * 2.0 + time * 0.48 + part * 1.15)
        + (part - 1.0) * 0.075
    );
    float breatheY = 0.020 * sin(time * 0.55 + part * 0.9);
    mat3 m = rotY(sin(time * 0.19) * 0.22 + ptr.x * 0.26)
           * rotX(0.20 + cos(time * 0.15) * 0.12 - ptr.y * 0.20);
    return m * arc + vec3(0.0, 0.10 + breatheY, 0.0);
  }

  // Modes 0, 1, 2: Smooth Analytical Blown-Glass S-Ribbon (zero noise loops!)
  float connectingMask = 1.0 - min(abs(uState - 1.0), 1.0);
  float speedBoost = 1.0 + 0.18 * traffic + 0.24 * connectingMask;

  float x = -1.36 + 2.72 * u + 0.18 * sin(u * PI * 2.0 + 0.35)
    + 0.028 * sin(u * 2.6 - time * 0.26 * speedBoost) * stateAmp + ptr.x * 0.045;
  float y = 0.02 + 0.96 * u + 0.29 * sin(u * PI * 2.15 - 0.12)
    + 0.036 * sin(u * 3.8 - time * 0.48 * speedBoost) * stateAmp
    + 0.018 * cos(u * 6.2 + time * 0.32) * stateAmp + ptr.y * 0.040;
  float z = 0.20 * sin(u * PI * 2.60 + 0.45)
    + 0.042 * cos(u * 3.4 - time * 0.38 * speedBoost) * stateAmp;

  vec2 spToPtr = vec2((x - ptr.x) * REF_ASPECT, y - ptr.y);
  float ptrInfluence = exp(-dot(spToPtr, spToPtr) * 3.2);
  y += ptrInfluence * 0.028 * sin(time * 1.8) * length(ptr);
  z += ptrInfluence * 0.065;

  float pw = computePulseWave(vec2(x, y));
  y += pw * 0.032;
  z += pw * 0.080;

  return vec3(x * REF_ASPECT, y, z);
}

void main() {
  float mode = uHeroMode;
  bool isMultiPart = (abs(mode - 4.0) < 0.5) || (abs(mode - 8.0) < 0.5);

  if (!isMultiPart && aPart > 0.5) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    vUV = aUV; vAngle = 0.0; vPart = aPart; vWorldPos = vec3(0.0);
    vTangent = vec3(1.0, 0.0, 0.0); vNormal = vec3(0.0, 0.0, 1.0);
    vViewDir = vec3(0.0, 0.0, 1.0); vPulseWave = 0.0; vCurvature = 0.0;
    vDepth = 0.0; vClipUV = vec2(2.0);
    return;
  }

  float energy = clamp(uEnergy, 0.0, 1.0);
  float traffic = clamp(uTrafficIntensity, 0.0, 1.0);
  vec2 ptr = clamp(uPointer, -1.0, 1.0);
  float stateAmp = mix(0.65, 1.0, energy);
  float angle = aUV.y * TAU;
  float ca = cos(angle);
  float sa = sin(angle);

  vec3 pos;
  vec3 T;
  vec3 N;
  float pw = 0.0;
  float curv = 0.0;

  // Mode 6: Biconvex Optical Glass Lens (fully analytical position + normal!)
  if (abs(mode - 6.0) < 0.5) {
    float theta = mix(0.004, PI - 0.004, clamp(aUV.x, 0.0, 1.0));
    float s = sin(theta);
    float c = cos(theta);
    float breathe = 1.0 + 0.032 * sin(uTime * 0.68) + 0.022 * traffic * sin(uTime * 1.45);
    pw = computePulseWave(vec2(0.0, 0.34));
    float radius = 0.365 * breathe * (1.0 + pw * 0.09);
    float thick = 0.112 * (1.0 + 0.06 * sin(uTime * 0.92)) * (1.0 + pw * 0.14);

    vec3 local = vec3(radius * s * ca, radius * s * sa, thick * c * (1.36 - 0.36 * c * c));
    vec3 localN = normalize(vec3(s * ca / radius, s * sa / radius, c / thick));
    vec3 localT = normalize(vec3(-sa, ca, 0.0));

    mat3 m = rotY(sin(uTime * 0.25) * 0.38 + ptr.x * 0.44)
           * rotX(0.22 + cos(uTime * 0.20) * 0.20 - ptr.y * 0.34)
           * rotZ(sin(uTime * 0.14) * 0.12);

    pos = m * local + vec3(0.0, 0.34 + 0.014 * sin(uTime * 0.55), 0.0);
    N = normalize(m * localN);
    T = normalize(m * localT);
    curv = 1.0 - abs(c);
  } else {
    // Only 3 evalSpine calls per vertex (previously 15!) + analytical lenticular normal
    bool isClosedLoop = (abs(mode - 3.0) < 0.5) || (abs(mode - 4.0) < 0.5);
    bool isMobius = abs(mode - 7.0) < 0.5;
    bool isAurora = abs(mode - 8.0) < 0.5;
    float eps = 0.005;
    float uPrev = isMobius ? (aUV.x - eps) : (isClosedLoop ? fract(aUV.x - eps + 1.0) : max(aUV.x - eps, 0.0));
    float uNext = isMobius ? (aUV.x + eps) : (isClosedLoop ? fract(aUV.x + eps) : min(aUV.x + eps, 1.0));

    vec3 cPos = evalSpine(aUV.x, aPart, mode, uTime, stateAmp, traffic, ptr);
    vec3 cPrev = evalSpine(uPrev, aPart, mode, uTime, stateAmp, traffic, ptr);
    vec3 cNext = evalSpine(uNext, aPart, mode, uTime, stateAmp, traffic, ptr);

    vec3 rawFwd = cNext - cPos;
    vec3 rawBack = cPos - cPrev;
    vec3 tFwd = length(rawFwd) > 1e-5 ? normalize(rawFwd) : vec3(1.0, 0.0, 0.0);
    vec3 tBack = length(rawBack) > 1e-5 ? normalize(rawBack) : tFwd;
    T = normalize(tFwd + tBack);
    curv = clamp(length(tFwd - tBack) * 14.0, 0.0, 1.0);

    vec3 refUp = (abs(mode - 3.0) < 0.5 || isMobius || abs(mode - 4.0) < 0.5)
      ? (length(cPos - vec3(0.0, 0.34, 0.0)) > 1e-4 ? normalize(cPos - vec3(0.0, 0.34, 0.0)) : vec3(0.0, 0.0, 1.0))
      : vec3(0.0, 0.0, 1.0);

    vec3 baseB = normalize(cross(T, refUp));
    vec3 baseN = normalize(cross(baseB, T));
    pw = computePulseWave(vec2(cPos.x / REF_ASPECT, cPos.y));

    float connectingMask = 1.0 - min(abs(uState - 1.0), 1.0);
    float halfWidth;
    float halfThick;
    float twist;

    if (abs(mode - 3.0) < 0.5) {
      halfWidth = 0.082 * (1.0 + pw * 0.08);
      halfThick = 0.017;
      twist = 0.55 + sin(aUV.x * TAU * 3.0) * 0.22 + sin(uTime * 0.35) * 0.12;
    } else if (abs(mode - 4.0) < 0.5) {
      halfWidth = (aPart < 0.5 ? 0.032 : (aPart < 1.5 ? 0.025 : 0.018)) * (1.0 + pw * 0.10);
      halfThick = aPart < 0.5 ? 0.010 : 0.008;
      twist = aPart * 0.7 + sin(aUV.x * TAU * 2.0 + uTime * 0.25) * 0.25;
    } else if (abs(mode - 5.0) < 0.5) {
      float taper = 0.65 + 0.35 * sin(aUV.x * PI);
      halfWidth = 0.155 * taper * (1.0 + pw * 0.10);
      halfThick = 0.024 * taper;
      twist = 0.32 + aUV.x * 3.2 + sin(aUV.x * 4.2 - uTime * 0.28) * 0.45 + uTime * 0.08;
    } else if (isMobius) {
      float breath = 1.0 + 0.04 * sin(uTime * 0.62) + 0.03 * traffic;
      halfWidth = 0.095 * breath * (1.0 + pw * 0.09);
      halfThick = 0.0145;
      twist = aUV.x * PI + 0.35 + sin(uTime * 0.24) * 0.14;
    } else if (isAurora) {
      float taper = pow(max(sin(aUV.x * PI), 1e-4), 0.48);
      float partWidth = aPart < 0.5 ? 0.068 : (aPart < 1.5 ? 0.056 : 0.044);
      halfWidth = partWidth * taper * (1.0 + 0.28 * traffic + pw * 0.12);
      halfThick = (aPart < 0.5 ? 0.015 : (aPart < 1.5 ? 0.013 : 0.011)) * taper;
      twist = 0.28 + (aUV.x - 0.5) * 1.15 + 0.22 * sin(aUV.x * PI * 2.0 - uTime * 0.38 + aPart * 1.2);
    } else {
      float waist = 0.80 + 0.20 * sin(aUV.x * TAU * 1.15 - 0.45) + 0.04 * cos(aUV.x * 5.0 + uTime * 0.24);
      float breath = 1.0 + 0.03 * sin(uTime * 0.62 + aUV.x * 3.4);
      halfWidth = 0.162 * waist * breath * (1.0 + pw * 0.10);
      halfThick = 0.026 * waist;
      twist =
        0.42
        + aUV.x * 4.20
        + sin(aUV.x * 3.1 - uTime * 0.24) * 0.38
        + uTime * (0.08 + 0.05 * connectingMask)
        + ptr.x * 0.16 * sin(aUV.x * PI)
        + pw * 0.28;
    }

    float ct = cos(twist);
    float st = sin(twist);
    vec3 B = normalize(baseB * ct + baseN * st);
    vec3 FN = normalize(-baseB * st + baseN * ct);

    pos = cPos + B * (ca * halfWidth) + FN * (sa * halfThick);
    // Exact analytical outward elliptical normal: (ca/halfWidth)*B + (sa/halfThick)*FN
    N = normalize(B * (ca * halfThick) + FN * (sa * halfWidth));
  }

  vUV = aUV;
  vAngle = angle;
  vPart = aPart;
  vWorldPos = pos;
  vTangent = T;
  vNormal = N;
  vPulseWave = pw;
  vCurvature = curv;

  vec3 camPos = vec3(0.0, 0.08, 2.55);
  vViewDir = normalize(camPos - pos);
  vDepth = pos.z;

  float persp = 2.55 / max(0.75, 2.55 - pos.z);
  float xMetric = pos.x * persp;
  float yMetric = (pos.y - 0.08) * persp + 0.08;

  float aspect = uResolution.x / max(uResolution.y, 1.0);
  // Isotropic aspect-locked projection: preserves exact 3D circular/knot proportions
  // on tall fullscreen panes (380x1080, phones) and wide panes without vertical stretching.
  float isoScale = min(1.0, aspect / REF_ASPECT);
  float focusY = 0.28;
  float tallShift = clamp((REF_ASPECT - aspect) * 0.45, 0.0, 0.14);
  vec2 clip = vec2(
    xMetric * isoScale / max(aspect, 0.001),
    (yMetric - focusY) * isoScale + (focusY - tallShift)
  );

  vClipUV = clip;
  gl_Position = vec4(clip, clamp(-pos.z * 0.45, -0.95, 0.95), 1.0);
}
