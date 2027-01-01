// Lens of rust-glass (MIT / Apache-2.0), reduced to the sheet of a window.
// The surface is flat in the middle and curves down at the outline, so the
// picture behind is pulled around at the edge.

cbuffer P : register(b0) {
    float4 rect;      // the window, in pixels of the monitor
    float2 screen;    // size of the monitor
    float radius, power;
    float bend, edge, outer, outer_edge;
    float dispersion, blur, lo, hi;
    float saturation, rim, ppp, shadow;
};
Texture2D desk : register(t0);
Texture2D old : register(t1);
SamplerState smp : register(s0);

struct V { float4 pos : SV_Position; };

V vs_all(uint i : SV_VertexID) {
    float2 c = float2((i << 1) & 2, i & 2);
    V o; o.pos = float4(c * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}

V vs_sheet(uint i : SV_VertexID) {
    float room = 48 * ppp;
    float2 p = lerp(rect.xy - room, rect.zw + room, float2(i & 1, i >> 1));
    V o; o.pos = float4(p / screen * float2(2, -2) + float2(-1, 1), 0, 1);
    return o;
}

// Fails for every pixel that is as before, so a query can count the others.
float4 ps_changed(V i) : SV_Target {
    int3 p = int3(i.pos.xy, 0);
    float3 d = abs(desk.Load(p).rgb - old.Load(p).rgb);
    if (max(d.r, max(d.g, d.b)) < 0.002) discard;
    return 0;
}

// Behind a window nobody has looked behind: the rows go on from both sides.
float4 ps_fill(V i) : SV_Target {
    bool left = i.pos.x < (rect.x + rect.z) / 2;
    if (rect.x < 1) left = false; else if (rect.z >= screen.x) left = true;
    return desk.Load(int3(clamp(left ? rect.x - 1 : rect.z, 0, screen.x - 1), i.pos.y, 0));
}

float3 squircle(float2 p, float2 h, float r, float n) {
    r = max(min(r, min(h.x, h.y)), 0.001);
    float2 s = float2(p.x >= 0 ? 1 : -1, p.y >= 0 ? 1 : -1);
    float2 q = abs(p) - (h - r);
    if (q.x > 0 && q.y > 0) {
        float2 u = q / r;
        float l = pow(pow(u.x, n) + pow(u.y, n), 1 / n);
        float2 g = float2(pow(u.x, n - 1), pow(u.y, n - 1)) * pow(l, 1 - n) / r;
        float gl = max(length(g), 1e-5);
        return float3((l - 1) / gl, s * g / gl);
    }
    float2 e = q - r;
    return e.x > e.y ? float3(e.x, s.x, 0) : float3(e.y, 0, s.y);
}

float bevel(float t) {
    float u = 1 - saturate(t);
    return 1 - sqrt(max(1 - u * u, 0));
}
float lens(float depth) {
    return outer * bevel(depth / max(outer_edge, 0.5)) - bend * bevel(depth / max(edge, 0.5));
}
float luma(float3 c) { return dot(c, float3(0.299, 0.587, 0.114)); }

float3 vivid(float3 c, float s) { return max(lerp(luma(c).xxx, c, s), 0); }

float3 cubic(float2 uv, float lod) {
    float w, h, m;
    desk.GetDimensions((uint)lod, w, h, m);
    float2 dim = float2(w, h), x = uv * dim - 0.5, f = frac(x), i = floor(x);
    float2 w0 = (1 - f) * (1 - f) * (1 - f) / 6, w1 = (4 - 6 * f * f + 3 * f * f * f) / 6, w3 = f * f * f / 6;
    float2 w2 = 1 - w0 - w1 - w3, g0 = w0 + w1, g1 = w2 + w3;
    float2 a = (i - 0.5 + w1 / g0) / dim, b = (i + 1.5 + w3 / g1) / dim;
    float3 c00 = desk.SampleLevel(smp, a, lod).rgb, c10 = desk.SampleLevel(smp, float2(b.x, a.y), lod).rgb;
    float3 c01 = desk.SampleLevel(smp, float2(a.x, b.y), lod).rgb, c11 = desk.SampleLevel(smp, b, lod).rgb;
    return lerp(lerp(c11, c01, g0.x), lerp(c10, c00, g0.x), g0.y);
}
float3 behind(float2 p, float r) {
    float2 uv = clamp(p, 0.5, screen - 0.5) / screen;
    if (r < 0.35) return desk.SampleLevel(smp, uv, 0).rgb;
    float lod = clamp(log2(1 + r * 0.75), 0, 6), l = floor(lod);
    float3 a = l < 0.5 ? desk.SampleLevel(smp, uv, 0).rgb : cubic(uv, l);
    return lerp(a, cubic(uv, l + 1), lod - l);
}

float4 ps_sheet(V i) : SV_Target {
    float2 p = i.pos.xy, mid = (rect.xy + rect.zw) / 2, h = (rect.zw - rect.xy) / 2;
    float3 f = squircle(p - mid, h, radius, power);
    float cover = smoothstep(0.72, -0.72, f.x);
    float away = squircle(p - mid - float2(0, 8 * ppp), h, radius, power).x;
    float room = 48 * ppp;
    float2 far2 = max(abs(p - mid) - h, 0);
    float shade = shadow / (1 + exp(away / (10 * ppp))) * (1 - smoothstep(room * 0.4, room, max(far2.x, far2.y)));
    if (cover <= 0) return float4(0, 0, 0, shade);

    float depth = max(-f.x, 0);
    float2 n = f.yz;
    float soft = blur * lerp(0.45, 1, smoothstep(0, max(edge, 1), depth));
    float2 light = normalize(float2(-0.5, -0.86));
    float facing = dot(n, light), close = max(facing, 0), far = max(-facing, 0);
    // Colours change their order on the far side, where light leaves the glass.
    float split = dispersion * lerp(1, -0.55, smoothstep(0, 0.5, far));
    float shift = lens(depth);
    float3 c;
    if (abs(shift) > 0.5) {
        // Near the rim one pixel covers many behind it, and colours split.
        float3 sum = 0, all = 0;
        [loop] for (int k = 0; k < 12; k++) {
            float t = (k + 0.5) / 12, sub = ((k * 5 + 2) % 12 + 0.5) / 12 - 0.5;
            float3 w = max(1 - abs(t - float3(0, 0.5, 1)) * 1.9, 0);
            float d = lens(max(depth + sub, 0)) * (1 + split * (1 - 2 * t)) - sub;
            sum += behind(p + n * d, soft) * w; all += w;
        }
        c = sum / all;
    } else c = behind(p, soft);

    // Light from around the window spills onto its edge.
    float spill = 0.09 * exp(-depth / max(edge * 0.8, 1));
    c = lerp(c, vivid(behind(p + n * (edge * 0.8 + 6 * ppp), 14 * ppp), 1.5), spill);
    c = vivid(c, saturation);
    c = lo + c * (hi - lo);

    float turned = smoothstep(0, 0.5, far);
    float e = 1 - smoothstep(0, max(min(min(h.x, h.y) * 0.95, 34 * ppp), 1), depth);
    c *= 1 - 0.05 * e * e * close;
    c = lerp(c, 1, 0.16 * e * e * far);
    // A fine dark line, then the rim that catches the light.
    float dg = max(depth - 0.18 * ppp, 0) / max(0.4 * ppp, 0.7);
    c *= 1 - 0.11 * exp(-dg * dg) * (1 - 0.92 * smoothstep(0.1, 0.8, far));
    float rw = max(ppp, 0.9), g = (depth - rw * 0.55) / (rw * 0.68);
    float fine = 0.55 * exp(-g * g) + 0.225 * exp(-depth / (rw * 3.2));
    float halo = exp(-depth / max(2 * ppp, 0.8)) * 0.384 * turned;
    float dir = 0.8 * pow(close, 1.6) + pow(far, 1.2), key = 0.34 + 0.66 * min(dir, 1);
    c = lerp(c, lerp(1, min(vivid(c, 1.4) * 1.5 + 0.15, 1), 0.25), saturate(rim * (key * fine + dir * halo)));
    float noise = frac(52.9829189 * frac(dot(p, float2(0.06711056, 0.00583715)))) - 0.5;
    c = saturate(c + noise / 255);
    return float4(c * cover, cover + shade * (1 - cover));
}
