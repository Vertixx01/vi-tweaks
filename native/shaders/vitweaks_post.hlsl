// Clean-room fullscreen post-processing & HDR10/scRGB color-grading shaders for VI Tweaks.

cbuffer PostFxConstants : register(b0)
{
    float2 texelSize;
    uint   colorMode;        // 0 = SDR, 1 = HDR10 (ST.2084 PQ BT.2020), 2 = scRGB (Linear FP16 BT.709)
    uint   hdrTonemapType;   // 0=Vanilla+, 1=RenoDRT-like, 2=ACES, 3=DICE, 4=Reinhard, 5=Neutwo, 6=ExpRolloff

    float  vibrancy;
    float  contrast;
    float  brightness;
    float  exposureEv;

    float  saturation;
    float  gammaMul;
    float  highlights;
    float  shadows;

    float  temperature;
    float  tint;
    float  sharpening;
    float  hdrEnabled;

    float  hdrPeakNits;
    float  hdrPaperWhiteNits;
    float  hdrShoulderStart;
    float  hdrBlackFloorFix;

    float  hdrVignetteStrength;
    float  hdrGradeStrength;
    float2 _pad;
};

Texture2D<float4> srcTex : register(t0);
SamplerState      linSamp : register(s0);

struct VSOut
{
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint vid : SV_VertexID)
{
    VSOut o;
    float2 p = float2((vid << 1) & 2, vid & 2);
    o.uv = p;
    o.pos = float4(p * float2(2.0f, -2.0f) + float2(-1.0f, 1.0f), 0.0f, 1.0f);
    return o;
}

// sRGB transfer functions
float3 SrgbToLinear(float3 c)
{
    float3 lo = c / 12.92f;
    float3 hi = pow(max(c + 0.055f, 0.0f) / 1.055f, 2.4f);
    return select(c <= 0.04045f, lo, hi);
}

float3 LinearToSrgb(float3 c)
{
    c = max(c, 0.0f);
    float3 lo = c * 12.92f;
    float3 hi = 1.055f * pow(c, 1.0f / 2.4f) - 0.055f;
    return select(c <= 0.0031308f, lo, hi);
}

// ST.2084 PQ transfer functions (1.0 == 10000 nits)
static const float PQ_M1 = 0.1593017578125f;
static const float PQ_M2 = 78.84375f;
static const float PQ_C1 = 0.8359375f;
static const float PQ_C2 = 18.8515625f;
static const float PQ_C3 = 18.6875f;

float3 PqToNits(float3 pq)
{
    float3 p = pow(max(pq, 0.0f), 1.0f / PQ_M2);
    float3 num = max(p - PQ_C1, 0.0f);
    float3 den = max(PQ_C2 - PQ_C3 * p, 1e-6f);
    return 10000.0f * pow(num / den, 1.0f / PQ_M1);
}

float3 NitsToPq(float3 nits)
{
    float3 y = pow(max(nits, 0.0f) / 10000.0f, PQ_M1);
    return pow((PQ_C1 + PQ_C2 * y) / (1.0f + PQ_C3 * y), PQ_M2);
}

// BT.2020 <-> BT.709 matrices
float3 Bt2020ToBt709(float3 c)
{
    return float3(
         1.6604910f * c.r - 0.5876411f * c.g - 0.0728499f * c.b,
        -0.1245505f * c.r + 1.1328999f * c.g - 0.0083494f * c.b,
        -0.0181508f * c.r - 0.1005789f * c.g + 1.1187297f * c.b
    );
}

float3 Bt709ToBt2020(float3 c)
{
    return float3(
        0.6274039f * c.r + 0.3292830f * c.g + 0.0433131f * c.b,
        0.0690973f * c.r + 0.9195404f * c.g + 0.0113623f * c.b,
        0.0163914f * c.r + 0.0880133f * c.g + 0.8955953f * c.b
    );
}

float Luma709(float3 c)
{
    return dot(c, float3(0.2126f, 0.7152f, 0.0722f));
}

// Contrast-adaptive 5-tap sharpening in linear space
float3 ApplySharpen(float2 uv, float3 center)
{
    if (sharpening <= 0.001f) return center;
    float3 n = srcTex.SampleLevel(linSamp, uv + float2(0.0f, -texelSize.y), 0).rgb;
    float3 s = srcTex.SampleLevel(linSamp, uv + float2(0.0f,  texelSize.y), 0).rgb;
    float3 e = srcTex.SampleLevel(linSamp, uv + float2( texelSize.x, 0.0f), 0).rgb;
    float3 w = srcTex.SampleLevel(linSamp, uv + float2(-texelSize.x, 0.0f), 0).rgb;
    float3 blur = (n + s + e + w) * 0.25f;
    float3 diff = center - blur;
    float clampMag = 0.18f;
    diff = clamp(diff, -clampMag, clampMag);
    return max(center + diff * (sharpening * 0.85f), 0.0f);
}

// Smooth perceptual highlight rolloff for HDR10/scRGB
float3 ApplyHdrToneMap(float3 c, float peakRatio)
{
    if (hdrTonemapType == 0u || hdrEnabled < 0.5f)
        return c;

    float shoulder = (hdrShoulderStart > 0.01f) ? hdrShoulderStart : 0.45f;
    float y = max(Luma709(c), 1e-6f);
    float mappedY = y;

    if (hdrTonemapType == 1u || hdrTonemapType == 5u) // Smooth RenoDRT / Neutwo rolloff
    {
        if (y > shoulder)
        {
            float t = (y - shoulder) / max(peakRatio - shoulder, 1e-4f);
            mappedY = shoulder + (peakRatio - shoulder) * (t / (1.0f + t));
        }
    }
    else if (hdrTonemapType == 2u) // ACES-style soft shoulder
    {
        float k = 1.0f / max(peakRatio, 1.0f);
        mappedY = (y * (2.51f * y + 0.03f)) / (y * (2.43f * y + 0.59f) + 0.14f) * peakRatio;
        mappedY = lerp(y, mappedY, saturate((y - shoulder) * 1.5f) * (1.0f - k * 0.15f));
    }
    else if (hdrTonemapType == 3u || hdrTonemapType == 6u) // DICE / Exponential rolloff
    {
        if (y > shoulder)
        {
            float span = max(peakRatio - shoulder, 1e-4f);
            mappedY = shoulder + span * (1.0f - exp(-(y - shoulder) / span));
        }
    }
    else // Reinhard
    {
        mappedY = y / (1.0f + y / max(peakRatio, 1.0f));
    }

    float scale = mappedY / y;
    return c * scale;
}

float3 ApplyColorGrading(float3 lin709, float2 uv)
{
    // Exposure + Brightness
    lin709 *= exp2(exposureEv);
    lin709 = max(lin709 + brightness * 0.15f, 0.0f);

    // Temperature (warm/cool) & Tint (green/magenta)
    lin709.r *= (1.0f + temperature * 0.12f + tint * 0.04f);
    lin709.g *= (1.0f - tint * 0.08f);
    lin709.b *= (1.0f - temperature * 0.12f + tint * 0.04f);
    lin709 = max(lin709, 0.0f);

    // Contrast around 18% mid-gray
    float mid = 0.18f;
    lin709 = mid * pow(max(lin709 / mid, 1e-6f), contrast);

    // Shadows & Highlights shaping
    float luma = Luma709(lin709);
    float shadowMask = 1.0f - smoothstep(0.0f, 0.35f, luma);
    float highMask   = smoothstep(0.35f, 1.0f, luma);
    lin709 *= lerp(1.0f, shadows, shadowMask);
    lin709 *= lerp(1.0f, highlights, highMask);

    // Gamma multiplier
    if (abs(gammaMul - 1.0f) > 0.001f)
    {
        lin709 = pow(max(lin709, 0.0f), gammaMul);
    }

    // Perceptual Vibrancy (boosts low-chroma pixels more than saturated ones)
    luma = Luma709(lin709);
    float maxC = max(lin709.r, max(lin709.g, lin709.b));
    float minC = min(lin709.r, min(lin709.g, lin709.b));
    float curSat = (maxC > 1e-5f) ? ((maxC - minC) / maxC) : 0.0f;
    float vibScale = 1.0f + vibrancy * (1.0f - curSat);
    lin709 = lerp(luma.xxx, lin709, max(vibScale * saturation, 0.0f));

    // Optional soft corner vignette adjustment
    if (hdrVignetteStrength > 0.001f)
    {
        float2 d = (uv - 0.5f) * 1.4142f;
        float vig = saturate(1.0f - dot(d, d) * 0.35f * hdrVignetteStrength);
        lin709 *= vig;
    }

    return max(lin709, 0.0f);
}

float4 PSMain(VSOut i) : SV_Target0
{
    float4 sampleVal = srcTex.SampleLevel(linSamp, i.uv, 0);
    float3 c = ApplySharpen(i.uv, sampleVal.rgb);

    if (colorMode == 1u) // HDR10 ST.2084 PQ BT.2020
    {
        float3 nits2020 = PqToNits(c);
        // Black-floor flare rolloff for OLEDs
        if (hdrBlackFloorFix > 0.001f)
        {
            nits2020 = max(nits2020 - hdrBlackFloorFix * 0.05f, 0.0f);
        }
        float pw = max(hdrPaperWhiteNits, 80.0f);
        float3 lin709 = Bt2020ToBt709(nits2020 / pw);
        lin709 = lerp(lin709, ApplyColorGrading(lin709, i.uv), saturate(hdrGradeStrength));
        lin709 = ApplyHdrToneMap(lin709, max(hdrPeakNits / pw, 1.0f));
        float3 outNits = Bt709ToBt2020(max(lin709, 0.0f)) * pw;
        return float4(NitsToPq(outNits), sampleVal.a);
    }
    else if (colorMode == 2u) // scRGB Linear FP16 (1.0 == 80 nits, BT.709)
    {
        float pw = max(hdrPaperWhiteNits, 80.0f);
        float3 lin709 = (c * 80.0f) / pw;
        if (hdrBlackFloorFix > 0.001f)
        {
            lin709 = max(lin709 - (hdrBlackFloorFix * 0.05f) / pw, 0.0f);
        }
        lin709 = lerp(lin709, ApplyColorGrading(lin709, i.uv), saturate(hdrGradeStrength));
        lin709 = ApplyHdrToneMap(lin709, max(hdrPeakNits / pw, 1.0f));
        return float4((lin709 * pw) / 80.0f, sampleVal.a);
    }
    else // Standard SDR
    {
        float3 lin709 = SrgbToLinear(c);
        lin709 = ApplyColorGrading(lin709, i.uv);
        return float4(saturate(LinearToSrgb(lin709)), sampleVal.a);
    }
}
