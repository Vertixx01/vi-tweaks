// VI Tweaks picture maths, version 1. GPL-3.0-or-later.
//
// One source for every place that applies a look:
//   - native/ (the hook) includes this file,
//   - the vi-tweaks build keeps a copy at crates/larp-gpu/src/grade.hlsl,
//   - src/lib/grade.ts translates this very file for the in-app preview, so keep to simple expressions,
//   - crates/vi-core/src/grade.rs is the reference the others are tested against.
// Change all of them together. shaders/grade-cases.txt holds the expected results.
//
// The includer declares these before including, or compiles with the cbuffer below.
#ifndef VT_GRADE_DECLARED
cbuffer Grade : register(b0) {
    uint2 vt_size;
    uint vt_space;        // 0: SDR, 1: HDR10 (PQ, BT.2020), 2: scRGB (linear, 1.0 = 80 nits)
    float vt_compare;     // share of the width, from the left, left untouched
    float vt_exposure;    // stops
    float vt_contrast;
    float vt_brightness;
    float vt_saturation;
    float vt_vibrance;
    float vt_gamma;
    float vt_highlights;
    float vt_shadows;
    float vt_temperature;
    float vt_tint;
    float vt_sharpening;
    float vt_dither;      // one step of the output format, 0 for none
    float vt_white;       // nits for ordinary white on an HDR output
    float vt_peak;        // nits to stay under, 0 to leave the top alone
    float vt_rolloff;     // share of the peak where roll-off starts
    float vt_black;
};
#endif

static const float3 VT_LUMA = float3(0.2126, 0.7152, 0.0722);
static const float VT_REFERENCE_WHITE = 203.0; // nits, BT.2408
static const float VT_PIVOT = 0.46;            // middle grey, encoded

float3 vt_pq_to_nits(float3 e) {
    float3 p = pow(saturate(e), 1.0 / 78.84375);
    return 10000.0 * pow(max(p - 0.8359375, 0.0) / (18.8515625 - 18.6875 * p), 1.0 / 0.1593017578125);
}
float3 vt_nits_to_pq(float3 n) {
    float3 y = pow(saturate(n / 10000.0), 0.1593017578125);
    return pow((0.8359375 + 18.8515625 * y) / (1.0 + 18.6875 * y), 78.84375);
}
float3 vt_2020_to_709(float3 c) {
    return float3(dot(c, float3(1.6604910, -0.5876411, -0.0728499)),
                  dot(c, float3(-0.1245505, 1.1328999, -0.0083494)),
                  dot(c, float3(-0.0181508, -0.1005789, 1.1187297)));
}
float3 vt_709_to_2020(float3 c) {
    return float3(dot(c, float3(0.6274039, 0.3292830, 0.0433131)),
                  dot(c, float3(0.0690973, 0.9195404, 0.0113623)),
                  dot(c, float3(0.0163914, 0.0880133, 0.8955953)));
}

// To linear light with ordinary white at 1.
float3 vt_decode(float3 c, uint space) {
    if (space == 1u) return vt_2020_to_709(vt_pq_to_nits(c)) / VT_REFERENCE_WHITE;
    if (space == 2u) return c * (80.0 / VT_REFERENCE_WHITE);
    return pow(saturate(c), 2.2);
}

float3 vt_look(float3 c) {
    c *= exp2(vt_exposure);
    float3 balance = float3(1.0 + 0.18 * vt_temperature, 1.0 - 0.10 * vt_tint, 1.0 - 0.18 * vt_temperature);
    c *= balance / dot(balance, VT_LUMA);

    // Shadows and highlights move brightness only, so colours keep their hue. Both curves are monotonic.
    float q = min(pow(max(dot(c, VT_LUMA), 0.0), 1.0 / 2.2), 1.0);
    c *= pow(1.0 + vt_shadows * (1.0 - q) * (1.0 - q) + 0.6 * vt_highlights * q * (1.0 - q), 2.2);

    // The rest works on display-like values, where equal steps look equal. The sign is kept for wide-gamut colours.
    float3 e = sign(c) * pow(abs(c), 1.0 / 2.2);
    e = sign(e) * VT_PIVOT * pow(abs(e) / VT_PIVOT, vt_contrast);
    e = sign(e) * pow(abs(e), 1.0 / vt_gamma);
    e += vt_brightness;
    float grey = dot(e, VT_LUMA);
    float top = max(e.r, max(e.g, e.b));
    float bottom = min(e.r, min(e.g, e.b));
    float colourful = saturate((top - bottom) / max(top, 1e-4));
    e = lerp(float3(grey, grey, grey), e, vt_saturation * (1.0 + vt_vibrance * (1.0 - colourful)));
    return sign(e) * pow(abs(e), 2.2);
}

// Back to what the display is sent.
float3 vt_encode(float3 c, uint space) {
    if (space == 0u) return pow(saturate(c), 1.0 / 2.2);
    float3 nits = c * vt_white;
    float top = max(nits.r, max(nits.g, nits.b));
    if (top > 0.0) {
        float to = top;
        if (vt_black > 0.0) {
            float lift = 0.5 * vt_black;
            to = max(to - lift * exp(-to / (4.0 * lift)), 0.0);
        }
        float knee = vt_peak * min(vt_rolloff, 0.98);
        if (vt_peak > 0.0 && to > knee) to = knee + (vt_peak - knee) * (1.0 - exp(-(to - knee) / (vt_peak - knee)));
        nits *= to / top;
    }
    return space == 1u ? vt_nits_to_pq(max(vt_709_to_2020(nits), 0.0)) : nits / 80.0;
}

float3 vt_grade(float3 c, uint space) {
    return vt_encode(vt_look(vt_decode(c, space)), space);
}

// Sharpens brightness from the four neighbours, limited to their range so edges do not ring. Takes encoded values.
float3 vt_sharpen(float3 c, float3 n, float3 s, float3 w, float3 e) {
    float centre = dot(c, VT_LUMA);
    float4 around = float4(dot(n, VT_LUMA), dot(s, VT_LUMA), dot(w, VT_LUMA), dot(e, VT_LUMA));
    float low = min(centre, min(min(around.x, around.y), min(around.z, around.w)));
    float high = max(centre, max(max(around.x, around.y), max(around.z, around.w)));
    float wanted = centre + vt_sharpening * (centre - dot(around, float4(0.25, 0.25, 0.25, 0.25)));
    float spread = 0.25 * (high - low);
    return max(c + (clamp(wanted, low - spread, high + spread) - centre), 0.0);
}

// Interleaved gradient noise, at most half a step either way, so strong settings do not band.
float vt_noise(uint2 at) {
    return frac(52.9829189 * frac(dot(float2(at), float2(0.06711056, 0.00583715)))) - 0.5;
}
