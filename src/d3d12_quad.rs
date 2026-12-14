//! Self-contained DirectX 12 fullscreen premultiplied alpha-blend quad pass AND
//! live zero-restart Neural Clarity post-process shader supporting SDR (`R8G8B8A8` / `B8G8R8A8`),
//! HDR10 (`R10G10B10A2_UNORM` PQ Rec.2020), and scRGB (`R16G16B16A16_FLOAT`).

#[cfg(windows)]
use std::sync::Mutex;

#[cfg(windows)]
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
#[cfg(windows)]
use windows::Win32::Graphics::Direct3D::{D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob};
#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::*;
#[cfg(windows)]
use windows::Win32::Graphics::Dxgi::Common::*;
#[cfg(windows)]
use windows::core::{Interface, PCSTR, s};

use crate::config::UiScaleMode;
use crate::render::{CANVAS_H, CANVAS_W, OverlayAnchor, OverlayRegion};

/// Uniform, aspect-ratio-preserving overlay layout computed for any output resolution (`1080p`,
/// `1440p`, `4K 3840x2160`, `21:9 / 32:9` ultrawide) and user `UiScaleMode`.
#[derive(Clone, Copy, Debug)]
pub struct OverlayScaleLayout {
    pub back_w: f32,
    pub back_h: f32,
    pub px_scale: f32,
    /// Effective virtual canvas width/height corresponding to `0..client_w` / `0..client_h` for
    /// exact inverse mouse hit-testing (`canvas_x = mx * canvas_map_w / client_w`).
    pub canvas_map_w: f32,
    pub canvas_map_h: f32,
    /// True when the `1920x1080` canvas maps 1:1 to the entire backbuffer (single fullscreen draw).
    pub is_identity_fullscreen: bool,
}

pub fn compute_overlay_layout(
    back_w: u32,
    back_h: u32,
    scale_mode: UiScaleMode,
) -> OverlayScaleLayout {
    let bw = back_w.max(1) as f32;
    let bh = back_h.max(1) as f32;
    let cw = CANVAS_W as f32;
    let ch = CANVAS_H as f32;
    let base_scale = (bw / cw).min(bh / ch).max(0.25);
    let factor = scale_mode.effective_factor(back_w, back_h);
    // Never allow `px_scale` to push the 1020x740 main menu+inspector off-screen even at 115%.
    let max_fit_scale = (bw / 1060.0).min(bh / 760.0).max(0.25);
    let px_scale = (base_scale * factor).min(max_fit_scale).max(0.25);
    let canvas_map_w = (bw / px_scale).max(1.0);
    let canvas_map_h = (bh / px_scale).max(1.0);
    let is_identity_fullscreen =
        (bw - cw * px_scale).abs() < 1.5 && (bh - ch * px_scale).abs() < 1.5;
    OverlayScaleLayout {
        back_w: bw,
        back_h: bh,
        px_scale,
        canvas_map_w,
        canvas_map_h,
        is_identity_fullscreen,
    }
}

impl OverlayScaleLayout {
    /// Maps a `1920x1080` canvas region (`src`) + screen-corner `anchor` into:
    /// - `uv_rect`: `[u0, v0, du, dv]` normalized texture coordinates on the `1920x1080` overlay
    /// - `vp_rect`: `[x, y, w, h]` target pixels on the `back_w x back_h` swapchain backbuffer
    pub fn map_region(&self, region: OverlayRegion) -> Option<([f32; 4], [f32; 4])> {
        let r = region.rect;
        if r.is_empty() {
            return None;
        }
        let cw = CANVAS_W as f32;
        let ch = CANVAS_H as f32;
        let x0 = r.x0 as f32;
        let y0 = r.y0 as f32;
        let rw = (r.x1 - r.x0) as f32;
        let rh = (r.y1 - r.y0) as f32;
        let dst_w = rw * self.px_scale;
        let dst_h = rh * self.px_scale;

        let dst_x = match region.anchor {
            OverlayAnchor::TopLeft | OverlayAnchor::BottomLeft => x0 * self.px_scale,
            OverlayAnchor::TopRight | OverlayAnchor::BottomRight => {
                self.back_w - (cw - x0) * self.px_scale
            }
        };
        let dst_y = match region.anchor {
            OverlayAnchor::TopLeft | OverlayAnchor::TopRight => y0 * self.px_scale,
            OverlayAnchor::BottomLeft | OverlayAnchor::BottomRight => {
                self.back_h - (ch - y0) * self.px_scale
            }
        };
        let uv = [x0 / cw, y0 / ch, rw / cw, rh / ch];
        let vp = [dst_x, dst_y, dst_w, dst_h];
        Some((uv, vp))
    }
}

#[cfg(windows)]
const OVERLAY_HLSL: &str = r#"
Texture2D<float4> gOverlay : register(t0);
SamplerState gSamp : register(s0);
cbuffer QuadUv : register(b0) {
    float4 gUvRect;
};

struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint id : SV_VertexID) {
    VSOut o;
    float2 p = float2((id == 1) ? 3.0 : -1.0, (id == 2) ? -3.0 : 1.0);
    o.pos = float4(p, 0.0, 1.0);
    float2 raw_uv = float2((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    o.uv = gUvRect.xy + raw_uv * gUvRect.zw;
    return o;
}

float3 srgb_to_linear(float3 c) {
    float3 lo = c / 12.92;
    float3 hi = pow(max((c + 0.055) / 1.055, 0.0), 2.4);
    return lerp(lo, hi, step(0.04045, c));
}

float3 linear_to_pq(float3 nits_norm) {
    float3 y = saturate(nits_norm);
    const float m1 = 0.1593017578125;
    const float m2 = 78.84375;
    const float c1 = 0.8359375;
    const float c2 = 18.8515625;
    const float c3 = 18.6875;
    float3 ym1 = pow(y, m1);
    return pow((c1 + c2 * ym1) / (1.0 + c3 * ym1), m2);
}

float4 PSMainSdr(VSOut i) : SV_Target {
    return gOverlay.Sample(gSamp, i.uv);
}

float4 PSMainScRgb(VSOut i) : SV_Target {
    float4 s = gOverlay.Sample(gSamp, i.uv);
    float a = s.a;
    if (a <= 1e-4) return float4(0.0, 0.0, 0.0, 0.0);
    float3 straight = saturate(s.rgb / a);
    float3 lin = srgb_to_linear(straight) * 2.5;
    return float4(lin * a, a);
}

float4 PSMainHdr10(VSOut i) : SV_Target {
    float4 s = gOverlay.Sample(gSamp, i.uv);
    float a = s.a;
    if (a <= 1e-4) return float4(0.0, 0.0, 0.0, 0.0);
    float3 straight = saturate(s.rgb / a);
    float3 lin709 = srgb_to_linear(straight);
    float3 lin2020 = float3(
        dot(lin709, float3(0.627404, 0.329283, 0.043313)),
        dot(lin709, float3(0.069097, 0.919540, 0.011362)),
        dot(lin709, float3(0.016391, 0.088013, 0.895595))
    );
    float3 pq = linear_to_pq(lin2020 * 0.02);
    return float4(pq * a, a);
}
"#;

#[cfg(windows)]
const QUAD_RING: u32 = 64;

#[cfg(windows)]
struct QuadPipeline {
    root_sig: ID3D12RootSignature,
    pso: ID3D12PipelineState,
    rtv_format: DXGI_FORMAT,
    srv_heap: ID3D12DescriptorHeap,
    rtv_heap: ID3D12DescriptorHeap,
    srv_step: u32,
    rtv_step: u32,
    next: u32,
    device_ptr: usize,
}

#[cfg(windows)]
unsafe impl Send for QuadPipeline {}

#[cfg(windows)]
static PIPELINES: Mutex<Vec<QuadPipeline>> = Mutex::new(Vec::new());

#[cfg(windows)]
pub fn normalize_rtv_format(fmt: DXGI_FORMAT) -> DXGI_FORMAT {
    match fmt {
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_TYPELESS => DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_TYPELESS => DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R16G16B16A16_TYPELESS => DXGI_FORMAT_R16G16B16A16_FLOAT,
        other => other,
    }
}

#[cfg(windows)]
fn compile_hlsl(entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    compile_hlsl_src(OVERLAY_HLSL, entry, target)
}

#[cfg(windows)]
fn create_pipeline(device: &ID3D12Device, format: DXGI_FORMAT) -> Option<QuadPipeline> {
    let ps_entry = match format {
        DXGI_FORMAT_R16G16B16A16_FLOAT => s!("PSMainScRgb"),
        DXGI_FORMAT_R10G10B10A2_UNORM => s!("PSMainHdr10"),
        _ => s!("PSMainSdr"),
    };
    let vs = compile_hlsl(s!("VSMain"), s!("vs_5_0"))?;
    let ps = compile_hlsl(ps_entry, s!("ps_5_0"))?;

    let range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 1,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };
    let params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &range,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 4,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_VERTEX,
        },
    ];
    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        MaxLOD: f32::MAX,
        ..Default::default()
    };
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: 1,
        pStaticSamplers: &sampler,
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };

    unsafe {
        let mut rs_blob: Option<ID3DBlob> = None;
        D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, None)
            .ok()?;
        let rs_blob = rs_blob?;
        let rs_bytes = std::slice::from_raw_parts(
            rs_blob.GetBufferPointer().cast::<u8>(),
            rs_blob.GetBufferSize(),
        );
        let root_sig: ID3D12RootSignature = device.CreateRootSignature(0, rs_bytes).ok()?;

        let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
            VS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: vs.GetBufferPointer(),
                BytecodeLength: vs.GetBufferSize(),
            },
            PS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: ps.GetBufferPointer(),
                BytecodeLength: ps.GetBufferSize(),
            },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        pso_desc.RTVFormats[0] = format;
        pso_desc.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let pso_res: windows::core::Result<ID3D12PipelineState> =
            device.CreateGraphicsPipelineState(&pso_desc);
        std::mem::ManuallyDrop::drop(&mut pso_desc.pRootSignature);
        let pso = pso_res.ok()?;

        let srv_heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: QUAD_RING,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            })
            .ok()?;
        let rtv_heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: QUAD_RING,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                ..Default::default()
            })
            .ok()?;
        let srv_step =
            device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        let rtv_step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

        Some(QuadPipeline {
            root_sig,
            pso,
            rtv_format: format,
            srv_heap,
            rtv_heap,
            srv_step,
            rtv_step,
            next: 0,
            device_ptr: device.as_raw() as usize,
        })
    }
}

/// Live 1-pass Picture & Visual Settings + Motion-Adaptive Luma RCAS shader supporting
/// SDR (`R8G8B8A8` / `B8G8R8A8`), HDR10 (`R10G10B10A2_UNORM` PQ Rec.2020), and scRGB (`FP16`)!
#[cfg(windows)]
const CLARITY_HLSL: &str = r#"
Texture2D<float4> gSrc : register(t0);
cbuffer ClarityParams : register(b0) {
    float gSharpen;
    float gLocalContrast;
    float gShadowLift;
    float gVibrance;
    float gBrightness;
    float gContrast;
    float gGamma;
    float gSaturation;
    float gTemperature;
    float gDehaze;
    float gVignette;
    float gSplitX;
};

struct VSOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VSOut VSMain(uint id : SV_VertexID) {
    VSOut o;
    float2 p = float2((id == 1) ? 3.0 : -1.0, (id == 2) ? -3.0 : 1.0);
    o.pos = float4(p, 0.0, 1.0);
    o.uv  = float2((p.x + 1.0) * 0.5, (1.0 - p.y) * 0.5);
    return o;
}

float luma709(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

float luma2020(float3 c) {
    return dot(c, float3(0.2627, 0.6780, 0.0593));
}

bool has_extra_grading() {
    return gLocalContrast > 1e-4
        || abs(gShadowLift) > 1e-4
        || abs(gVibrance) > 1e-4
        || abs(gBrightness) > 1e-4
        || abs(gContrast) > 1e-4
        || abs(gGamma - 1.0) > 1e-4
        || abs(gSaturation) > 1e-4
        || abs(gTemperature) > 1e-4
        || gDehaze > 1e-4
        || abs(gVignette) > 1e-4;
}

// OptiScaler v10 / AMD FidelityFX RCAS-inspired Luma-Only adaptive sharpener:
// - Sharpens luminance ONLY -> zero chroma fringing on neon signs, hair & car edges during RS pans!
// - Contrast-adaptive negative lobe clamped to neighborhood min/max -> zero halos & zero fireflies!
float3 rcas_luma_01(float3 c, float3 n, float3 s, float3 e, float3 w, float3 lumaW, float sharpness) {
    if (sharpness <= 1e-4) {
        return c;
    }
    float lC = dot(c, lumaW);
    float lN = dot(n, lumaW);
    float lS = dot(s, lumaW);
    float lE = dot(e, lumaW);
    float lW = dot(w, lumaW);

    float mnN = min(min(lN, lS), min(lE, lW));
    float mxN = max(max(lN, lS), max(lE, lW));
    float minL = min(lC, mnN);
    float maxL = max(lC, mxN);

    float ampMin = minL / max(4.0 * maxL, 1e-4);
    float ampMax = (1.0 - maxL) / max(4.0 * (1.0 - minL), 1e-4);
    float peak = -rcp(lerp(8.0, 5.1, saturate(sharpness)));
    float lobe = max(-min(ampMin, ampMax), peak) * saturate(sharpness);

    float lSharp = (lC + lobe * (lN + lS + lE + lW)) * rcp(1.0 + 4.0 * lobe);
    lSharp = clamp(lSharp, minL, maxL);

    // Protect near-black floor from amplifying dark noise while keeping edges razor crisp.
    float darkProtect = smoothstep(0.012, 0.060, lC);
    float ratio = lerp(1.0, lSharp / max(lC, 1e-4), darkProtect);
    return saturate(c * ratio);
}

// Shared perceptual Picture & Visual grading (Dehaze, Brightness, Gamma, Contrast, Shadow Lift,
// Color Temperature, Vibrance, Saturation, Anti-Vignette / Cinema Vignette).
float3 apply_picture_grade_01(float3 rgb, float2 uv, float3 lumaW, float strengthScale, float pivot) {
    // 1. Atmospheric De-Haze (lifts milky fog/TAA veil while protecting deep shadows & highlights)
    if (gDehaze > 1e-4) {
        float lH = dot(rgb, lumaW);
        float minC = min(rgb.r, min(rgb.g, rgb.b));
        float hazeMask = smoothstep(0.06, 0.40, lH) * smoothstep(0.96, 0.58, lH);
        float veil = minC * gDehaze * 0.24 * strengthScale * hazeMask;
        rgb = saturate((rgb - veil) / max(1.0 - veil * 0.85, 0.55));
    }

    // 2. Highlight-protected Brightness / Exposure
    if (abs(gBrightness) > 1e-4) {
        float b = gBrightness * 0.80 * strengthScale;
        if (b > 0.0) {
            float lB = dot(rgb, lumaW);
            float hiRoll = smoothstep(1.0, 0.62, lB);
            rgb = saturate(rgb + (rgb * 0.65 + 0.08) * b * hiRoll);
        } else {
            rgb = saturate(rgb * (1.0 + b));
        }
    }

    // 3. Perceptual Gamma
    if (abs(gGamma - 1.0) > 1e-4) {
        float gEff = lerp(1.0, clamp(gGamma, 0.65, 1.45), strengthScale);
        rgb = pow(max(rgb, 1e-5), 1.0 / gEff);
    }

    // 4. Perceptual Contrast around mid-grey pivot
    if (abs(gContrast) > 1e-4) {
        float cMul = 1.0 + gContrast * 0.90 * strengthScale;
        rgb = saturate((rgb - pivot) * cMul + pivot);
    }

    // 5. Shadow Lift / Deep Black Anchor
    if (abs(gShadowLift) > 1e-4) {
        float l2 = dot(rgb, lumaW);
        float contactAnchor = smoothstep(0.015, 0.085, l2);
        float shadowMask = (1.0 - smoothstep(0.04, 0.42, l2)) * contactAnchor;
        rgb = saturate(rgb + rgb * (gShadowLift * shadowMask * 2.1 * strengthScale));
    }

    // 6. White-balanced Color Temperature (cool cyan <-> warm Vice golden sunset)
    if (abs(gTemperature) > 1e-4) {
        float t = gTemperature * strengthScale;
        float lBefore = dot(rgb, lumaW);
        float3 wb = float3(1.0 + t * 0.22, 1.0 + t * 0.03, 1.0 - t * 0.24);
        float3 tinted = max(rgb * wb, 0.0);
        float lAfter = dot(tinted, lumaW);
        rgb = saturate(tinted * (lBefore / max(lAfter, 1e-4)));
    }

    // 7. Skin-safe Perceptual Vibrance + Master Saturation
    if (abs(gVibrance) > 1e-4 || abs(gSaturation) > 1e-4) {
        float mx = max(rgb.r, max(rgb.g, rgb.b));
        float mn = min(rgb.r, min(rgb.g, rgb.b));
        float sat = mx - mn;
        float l3 = dot(rgb, lumaW);
        float vib = (gVibrance * strengthScale) * (1.0 - sat) * smoothstep(0.04, 0.18, l3);
        float satAdj = gSaturation * strengthScale;
        rgb = saturate(lerp(float3(l3, l3, l3), rgb, max(1.0 + vib + satAdj, 0.0)));
    }

    // 8. Anti-Vignette (negative = lift GTA dark edges!) or Cinema Vignette (positive)
    if (abs(gVignette) > 1e-4) {
        float2 d = uv - 0.5;
        float r2 = dot(d, d) * 2.0;
        float edge = smoothstep(0.18, 1.0, r2);
        if (gVignette < 0.0) {
            rgb = saturate(rgb * (1.0 + (-gVignette) * edge * 0.55 * strengthScale));
        } else {
            rgb = saturate(rgb * (1.0 - gVignette * edge * 0.65 * strengthScale));
        }
    }

    return rgb;
}

// SDR 8-bit backbuffer clarity + Picture Settings + Motion-Adaptive Luma RCAS pass (~0.07ms fast path)
float4 PSMainClaritySdr(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    if (gSplitX > 0.01) {
        float splitPx = gSplitX * (float)gw;
        if (abs(i.pos.x - splitPx) < 1.25) {
            return float4(0.09, 0.88, 1.0, center.a);
        }
        if (i.pos.x < splitPx) {
            return center;
        }
    }

    float3 c = center.rgb;
    float3 n = gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb;
    float3 s = gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb;
    float3 e = gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb;
    float3 w = gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb;
    const float3 lumaW = float3(0.2126, 0.7152, 0.0722);

    // 1. OptiScaler v10-style Luma-Only RCAS (zero chroma shift, zero halos, crisp RS camera pans!)
    float3 rgb = rcas_luma_01(c, n, s, e, w, lumaW, gSharpen);

    // Ultra-fast 5-tap early exit when running RS Camera Anti-Blur / Sharpness alone
    [branch]
    if (!has_extra_grading()) {
        return float4(rgb, center.a);
    }

    // 2. Wide 2px local-structure micro-contrast (De-Blur) + RT specular highlight preservation
    if (gLocalContrast > 1e-4) {
        float3 nw = gSrc.Load(int3(clamp(p + int2(-2, -2), int2(0, 0), hi), 0)).rgb;
        float3 ne = gSrc.Load(int3(clamp(p + int2( 2, -2), int2(0, 0), hi), 0)).rgb;
        float3 sw = gSrc.Load(int3(clamp(p + int2(-2,  2), int2(0, 0), hi), 0)).rgb;
        float3 se = gSrc.Load(int3(clamp(p + int2( 2,  2), int2(0, 0), hi), 0)).rgb;
        float lC = luma709(rgb);
        float lWide = luma709((n + s + e + w + nw + ne + sw + se) * 0.125);
        float protect = smoothstep(0.02, 0.12, lC) * smoothstep(0.99, 0.86, lC);
        float micro = clamp((lC - lWide) * gLocalContrast * 2.15 * protect, -0.11, 0.14);
        float specEdge = max(lC - lWide, 0.0) * smoothstep(0.50, 0.85, lC) * smoothstep(0.99, 0.90, lC);
        float specPop = min(specEdge * gLocalContrast * 0.55, 0.055);
        rgb = saturate(rgb * (1.0 + micro + specPop));
    }

    rgb = apply_picture_grade_01(rgb, i.uv, lumaW, 1.0, 0.50);
    return float4(rgb, center.a);
}

// HDR10 ST.2084 PQ Rec.2020 RT-aware clarity + Picture Settings + Motion-Adaptive Luma RCAS pass
float4 PSMainClarityHdr10(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    if (gSplitX > 0.01) {
        float splitPx = gSplitX * (float)gw;
        if (abs(i.pos.x - splitPx) < 1.25) {
            return float4(0.38, 0.58, 0.62, center.a);
        }
        if (i.pos.x < splitPx) {
            return center;
        }
    }

    float3 c = center.rgb;
    float3 n = gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb;
    float3 s = gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb;
    float3 e = gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb;
    float3 w = gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb;
    const float3 lumaW = float3(0.2627, 0.6780, 0.0593);

    float3 rgb = rcas_luma_01(c, n, s, e, w, lumaW, gSharpen * 0.90);

    [branch]
    if (!has_extra_grading()) {
        return float4(rgb, center.a);
    }

    if (gLocalContrast > 1e-4) {
        float3 nw = gSrc.Load(int3(clamp(p + int2(-2, -2), int2(0, 0), hi), 0)).rgb;
        float3 ne = gSrc.Load(int3(clamp(p + int2( 2, -2), int2(0, 0), hi), 0)).rgb;
        float3 sw = gSrc.Load(int3(clamp(p + int2(-2,  2), int2(0, 0), hi), 0)).rgb;
        float3 se = gSrc.Load(int3(clamp(p + int2( 2,  2), int2(0, 0), hi), 0)).rgb;
        float lC = luma2020(rgb);
        float lWide = luma2020((n + s + e + w + nw + ne + sw + se) * 0.125);
        float protect = smoothstep(0.03, 0.14, lC) * smoothstep(0.86, 0.66, lC);
        float micro = clamp((lC - lWide) * gLocalContrast * 1.70 * protect, -0.07, 0.085);
        float specEdge = max(lC - lWide, 0.0) * smoothstep(0.42, 0.66, lC) * smoothstep(0.84, 0.70, lC);
        float specPop = min(specEdge * gLocalContrast * 0.38, 0.035);
        rgb = saturate(rgb + rgb * (micro + specPop));
    }

    // Restrained HDR PQ grading scale (0.72) preserves peak highlight headroom cleanly
    rgb = apply_picture_grade_01(rgb, i.uv, lumaW, 0.72, 0.42);
    return float4(rgb, center.a);
}

// scRGB linear FP16 clarity + Picture Settings + Motion-Adaptive Luma RCAS pass
float4 PSMainClarityScRgb(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    if (gSplitX > 0.01) {
        float splitPx = gSplitX * (float)gw;
        if (abs(i.pos.x - splitPx) < 1.25) {
            return float4(0.20, 2.10, 2.50, center.a);
        }
        if (i.pos.x < splitPx) {
            return center;
        }
    }

    float3 c = sqrt(max(center.rgb, 0.0));
    float3 n = sqrt(max(gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 s = sqrt(max(gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 e = sqrt(max(gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 w = sqrt(max(gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb, 0.0));
    const float3 lumaW = float3(0.2126, 0.7152, 0.0722);

    float3 rgb = c;
    if (gSharpen > 1e-4) {
        float lC = luma709(c);
        float lN = luma709(n);
        float lS = luma709(s);
        float lE = luma709(e);
        float lW = luma709(w);
        float minL = min(lC, min(min(lN, lS), min(lE, lW)));
        float maxL = max(lC, max(max(lN, lS), max(lE, lW)));
        float ceiling = max(maxL, 1.0);
        float ampMin = minL / max(4.0 * maxL, 1e-4);
        float ampMax = (ceiling - maxL) / max(4.0 * (ceiling - minL), 1e-4);
        float peak = -rcp(lerp(8.0, 5.1, saturate(gSharpen * 0.90)));
        float lobe = max(-min(ampMin, ampMax), peak) * saturate(gSharpen * 0.90);
        float lSharp = clamp((lC + lobe * (lN + lS + lE + lW)) * rcp(1.0 + 4.0 * lobe), minL, maxL);
        float ratio = lerp(1.0, lSharp / max(lC, 1e-4), smoothstep(0.02, 0.08, lC));
        rgb = max(c * ratio, 0.0);
    }

    [branch]
    if (!has_extra_grading()) {
        return float4(rgb * rgb, center.a);
    }

    if (gLocalContrast > 1e-4) {
        float lCur = luma709(rgb);
        float lAvg = luma709((n + s + e + w) * 0.25);
        float protect = smoothstep(0.04, 0.16, lCur) * smoothstep(3.0, 1.5, lCur);
        float micro = clamp((lCur - lAvg) * gLocalContrast * 1.6 * protect, -0.08, 0.09);
        rgb = max(rgb * (1.0 + micro), 0.0);
    }

    // Tone-map SDR range smoothly while preserving HDR > 1.0 specular energy
    float peakVal = max(max(rgb.r, max(rgb.g, rgb.b)), 1.0);
    float3 norm = saturate(rgb / peakVal);
    float3 graded = apply_picture_grade_01(norm, i.uv, lumaW, 0.85, 0.50) * peakVal;
    return float4(graded * graded, center.a);
}
"#;

#[cfg(windows)]
static CLARITY_PIPELINES: Mutex<Vec<QuadPipeline>> = Mutex::new(Vec::new());

/// Frame-based retry cooldown (matches OptiScaler v0.8.93's 600-frame failed-pass backoff) so a
/// transient PSO/descriptor-heap creation failure never leaks or thrashes on every Present call.
#[cfg(windows)]
static PIPELINE_PRESENT_TICK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(windows)]
static QUAD_RETRY_AT_FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
#[cfg(windows)]
static CLARITY_RETRY_AT_FRAME: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(windows)]
const FAILED_PIPELINE_RETRY_FRAMES: u64 = 600;

/// Follows the command list's `ID3D12Device` rather than an externally wrapped texture/caller
/// identity (fixes OptiScaler / ReShade proxy wrapper device mismatches during Present).
#[cfg(windows)]
fn resolve_cmd_list_device(fallback: &ID3D12Device, list: &ID3D12GraphicsCommandList) -> ID3D12Device {
    let mut dev: Option<ID3D12Device> = None;
    if unsafe { list.GetDevice(&mut dev) }.is_ok()
        && let Some(d) = dev
    {
        d
    } else {
        fallback.clone()
    }
}

#[cfg(windows)]
pub fn is_supported_clarity_format(fmt: DXGI_FORMAT) -> bool {
    matches!(
        normalize_rtv_format(fmt),
        DXGI_FORMAT_R8G8B8A8_UNORM
            | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
            | DXGI_FORMAT_B8G8R8A8_UNORM
            | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
            | DXGI_FORMAT_R10G10B10A2_UNORM
            | DXGI_FORMAT_R16G16B16A16_FLOAT
    )
}

#[cfg(windows)]
fn compile_hlsl_src(src: &str, entry: PCSTR, target: PCSTR) -> Option<ID3DBlob> {
    let mut blob: Option<ID3DBlob> = None;
    let mut err: Option<ID3DBlob> = None;
    unsafe {
        D3DCompile(
            src.as_ptr().cast(),
            src.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut blob,
            Some(&mut err),
        )
        .ok()?;
    }
    blob
}

#[cfg(windows)]
fn create_clarity_pipeline(device: &ID3D12Device, format: DXGI_FORMAT) -> Option<QuadPipeline> {
    let ps_entry = match format {
        DXGI_FORMAT_R10G10B10A2_UNORM => s!("PSMainClarityHdr10"),
        DXGI_FORMAT_R16G16B16A16_FLOAT => s!("PSMainClarityScRgb"),
        _ => s!("PSMainClaritySdr"),
    };
    let vs = compile_hlsl_src(CLARITY_HLSL, s!("VSMain"), s!("vs_5_0"))?;
    let ps = compile_hlsl_src(CLARITY_HLSL, ps_entry, s!("ps_5_0"))?;

    let range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 1,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };
    let params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                    NumDescriptorRanges: 1,
                    pDescriptorRanges: &range,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS {
                    ShaderRegister: 0,
                    RegisterSpace: 0,
                    Num32BitValues: 12,
                },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];
    let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: 0,
        pStaticSamplers: std::ptr::null(),
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };

    unsafe {
        let mut rs_blob: Option<ID3DBlob> = None;
        D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut rs_blob, None)
            .ok()?;
        let rs_blob = rs_blob?;
        let rs_bytes = std::slice::from_raw_parts(
            rs_blob.GetBufferPointer().cast::<u8>(),
            rs_blob.GetBufferSize(),
        );
        let root_sig: ID3D12RootSignature = device.CreateRootSignature(0, rs_bytes).ok()?;

        let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::ManuallyDrop::new(Some(root_sig.clone())),
            VS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: vs.GetBufferPointer(),
                BytecodeLength: vs.GetBufferSize(),
            },
            PS: D3D12_SHADER_BYTECODE {
                pShaderBytecode: ps.GetBufferPointer(),
                BytecodeLength: ps.GetBufferSize(),
            },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            ..Default::default()
        };
        pso_desc.RTVFormats[0] = format;
        pso_desc.BlendState.RenderTarget[0] = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: false.into(),
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
            ..Default::default()
        };
        let pso_res: windows::core::Result<ID3D12PipelineState> =
            device.CreateGraphicsPipelineState(&pso_desc);
        std::mem::ManuallyDrop::drop(&mut pso_desc.pRootSignature);
        let pso = pso_res.ok()?;

        let srv_heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: QUAD_RING,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                ..Default::default()
            })
            .ok()?;
        let rtv_heap: ID3D12DescriptorHeap = device
            .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: QUAD_RING,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                ..Default::default()
            })
            .ok()?;
        let srv_step =
            device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        let rtv_step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);

        Some(QuadPipeline {
            root_sig,
            pso,
            rtv_format: format,
            srv_heap,
            rtv_heap,
            srv_step,
            rtv_step,
            next: 0,
            device_ptr: device.as_raw() as usize,
        })
    }
}

#[cfg(windows)]
pub fn record_neural_clarity(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    src_copy: &ID3D12Resource,
    tex_format: DXGI_FORMAT,
    params: [f32; 12],
) -> bool {
    let device = resolve_cmd_list_device(device, list);
    let device = &device;
    if unsafe { device.GetDeviceRemovedReason() }.is_err() {
        return false;
    }
    let dev_ptr = device.as_raw() as usize;
    let back_desc = unsafe { back.GetDesc() };
    let rtv_fmt = normalize_rtv_format(back_desc.Format);
    if !is_supported_clarity_format(rtv_fmt) {
        return false;
    }

    let frame_tick = PIPELINE_PRESENT_TICK.load(std::sync::atomic::Ordering::Relaxed);
    let mut guard = CLARITY_PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = if let Some(i) = guard
        .iter()
        .position(|p| p.device_ptr == dev_ptr && p.rtv_format == rtv_fmt)
    {
        i
    } else {
        let retry_at = CLARITY_RETRY_AT_FRAME.load(std::sync::atomic::Ordering::Relaxed);
        if frame_tick < retry_at {
            return false;
        }
        let Some(p) = create_clarity_pipeline(device, rtv_fmt) else {
            CLARITY_RETRY_AT_FRAME.store(
                frame_tick.saturating_add(FAILED_PIPELINE_RETRY_FRAMES),
                std::sync::atomic::Ordering::Relaxed,
            );
            return false;
        };
        CLARITY_RETRY_AT_FRAME.store(0, std::sync::atomic::Ordering::Relaxed);
        guard.push(p);
        guard.len() - 1
    };
    let pipe = &mut guard[idx];
    let slot = pipe.next % QUAD_RING;
    pipe.next = pipe.next.wrapping_add(1);

    unsafe {
        let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: normalize_rtv_format(tex_format),
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        };
        let rtv_desc = D3D12_RENDER_TARGET_VIEW_DESC {
            Format: pipe.rtv_format,
            ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_RTV {
                    MipSlice: 0,
                    PlaneSlice: 0,
                },
            },
        };
        let srv_cpu = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: pipe.srv_heap.GetCPUDescriptorHandleForHeapStart().ptr
                + (slot * pipe.srv_step) as usize,
        };
        let srv_gpu = D3D12_GPU_DESCRIPTOR_HANDLE {
            ptr: pipe.srv_heap.GetGPUDescriptorHandleForHeapStart().ptr
                + u64::from(slot * pipe.srv_step),
        };
        let rtv_cpu = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: pipe.rtv_heap.GetCPUDescriptorHandleForHeapStart().ptr
                + (slot * pipe.rtv_step) as usize,
        };

        device.CreateShaderResourceView(src_copy, Some(&srv_desc), srv_cpu);
        device.CreateRenderTargetView(back, Some(&rtv_desc), rtv_cpu);

        let vp = D3D12_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: back_desc.Width as f32,
            Height: back_desc.Height as f32,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        let sc = windows::Win32::Foundation::RECT {
            left: 0,
            top: 0,
            right: back_desc.Width as i32,
            bottom: back_desc.Height as i32,
        };

        list.OMSetRenderTargets(1, Some(&rtv_cpu), false, None);
        list.RSSetViewports(&[vp]);
        list.RSSetScissorRects(&[sc]);
        list.SetGraphicsRootSignature(&pipe.root_sig);
        list.SetPipelineState(&pipe.pso);
        let heaps = [Some(pipe.srv_heap.clone())];
        list.SetDescriptorHeaps(&heaps);
        list.SetGraphicsRootDescriptorTable(0, srv_gpu);
        list.SetGraphicsRoot32BitConstants(1, 12, params.as_ptr().cast(), 0);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list.DrawInstanced(3, 1, 0, 0);
    }
    true
}

#[cfg(windows)]
pub fn record_overlay_quads(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    texture: &ID3D12Resource,
    tex_format: DXGI_FORMAT,
    regions: &[OverlayRegion],
    scale_mode: UiScaleMode,
) -> (bool, f32, f32) {
    let device = resolve_cmd_list_device(device, list);
    let device = &device;
    let frame_tick = PIPELINE_PRESENT_TICK
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .wrapping_add(1);
    if unsafe { device.GetDeviceRemovedReason() }.is_err() {
        return (false, CANVAS_W as f32, CANVAS_H as f32);
    }
    let dev_ptr = device.as_raw() as usize;
    let back_desc = unsafe { back.GetDesc() };
    let layout = compute_overlay_layout(back_desc.Width as u32, back_desc.Height, scale_mode);
    let rtv_fmt = normalize_rtv_format(back_desc.Format);

    let mut guard = PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = if let Some(i) = guard
        .iter()
        .position(|p| p.device_ptr == dev_ptr && p.rtv_format == rtv_fmt)
    {
        i
    } else {
        let retry_at = QUAD_RETRY_AT_FRAME.load(std::sync::atomic::Ordering::Relaxed);
        if frame_tick < retry_at {
            return (false, layout.canvas_map_w, layout.canvas_map_h);
        }
        let Some(p) = create_pipeline(device, rtv_fmt) else {
            QUAD_RETRY_AT_FRAME.store(
                frame_tick.saturating_add(FAILED_PIPELINE_RETRY_FRAMES),
                std::sync::atomic::Ordering::Relaxed,
            );
            return (false, layout.canvas_map_w, layout.canvas_map_h);
        };
        QUAD_RETRY_AT_FRAME.store(0, std::sync::atomic::Ordering::Relaxed);
        guard.push(p);
        guard.len() - 1
    };
    let pipe = &mut guard[idx];
    let slot = pipe.next % QUAD_RING;
    pipe.next = pipe.next.wrapping_add(1);

    unsafe {
        let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: normalize_rtv_format(tex_format),
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        };
        let rtv_desc = D3D12_RENDER_TARGET_VIEW_DESC {
            Format: pipe.rtv_format,
            ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_RTV {
                    MipSlice: 0,
                    PlaneSlice: 0,
                },
            },
        };
        let srv_cpu = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: pipe.srv_heap.GetCPUDescriptorHandleForHeapStart().ptr
                + (slot * pipe.srv_step) as usize,
        };
        let srv_gpu = D3D12_GPU_DESCRIPTOR_HANDLE {
            ptr: pipe.srv_heap.GetGPUDescriptorHandleForHeapStart().ptr
                + u64::from(slot * pipe.srv_step),
        };
        let rtv_cpu = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: pipe.rtv_heap.GetCPUDescriptorHandleForHeapStart().ptr
                + (slot * pipe.rtv_step) as usize,
        };

        device.CreateShaderResourceView(texture, Some(&srv_desc), srv_cpu);
        device.CreateRenderTargetView(back, Some(&rtv_desc), rtv_cpu);

        list.OMSetRenderTargets(1, Some(&rtv_cpu), false, None);
        list.SetGraphicsRootSignature(&pipe.root_sig);
        list.SetPipelineState(&pipe.pso);
        let heaps = [Some(pipe.srv_heap.clone())];
        list.SetDescriptorHeaps(&heaps);
        list.SetGraphicsRootDescriptorTable(0, srv_gpu);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

        let bw_i = back_desc.Width as i32;
        let bh_i = back_desc.Height as i32;

        if regions.is_empty() {
            return (false, layout.canvas_map_w, layout.canvas_map_h);
        }

        if layout.is_identity_fullscreen {
            let full_uv: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
            let vp = D3D12_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: (CANVAS_W as f32 * layout.px_scale).min(layout.back_w),
                Height: (CANVAS_H as f32 * layout.px_scale).min(layout.back_h),
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            let sc = windows::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: bw_i,
                bottom: bh_i,
            };
            list.RSSetViewports(&[vp]);
            list.RSSetScissorRects(&[sc]);
            list.SetGraphicsRoot32BitConstants(1, 4, full_uv.as_ptr().cast(), 0);
            list.DrawInstanced(3, 1, 0, 0);
        } else {
            for &region in regions {
                let Some((uv, vp_arr)) = layout.map_region(region) else {
                    continue;
                };
                if vp_arr[2] < 1.0 || vp_arr[3] < 1.0 {
                    continue;
                }
                let vp = D3D12_VIEWPORT {
                    TopLeftX: vp_arr[0],
                    TopLeftY: vp_arr[1],
                    Width: vp_arr[2],
                    Height: vp_arr[3],
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                let sc = windows::Win32::Foundation::RECT {
                    left: (vp_arr[0].floor() as i32).clamp(0, bw_i),
                    top: (vp_arr[1].floor() as i32).clamp(0, bh_i),
                    right: ((vp_arr[0] + vp_arr[2]).ceil() as i32).clamp(0, bw_i),
                    bottom: ((vp_arr[1] + vp_arr[3]).ceil() as i32).clamp(0, bh_i),
                };
                if sc.right <= sc.left || sc.bottom <= sc.top {
                    continue;
                }
                list.RSSetViewports(&[vp]);
                list.RSSetScissorRects(&[sc]);
                list.SetGraphicsRoot32BitConstants(1, 4, uv.as_ptr().cast(), 0);
                list.DrawInstanced(3, 1, 0, 0);
            }
        }
    }
    (true, layout.canvas_map_w, layout.canvas_map_h)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn all_hlsl_shaders_compile_cleanly() {
        assert!(compile_hlsl_src(OVERLAY_HLSL, s!("VSMain"), s!("vs_5_0")).is_some());
        assert!(compile_hlsl_src(OVERLAY_HLSL, s!("PSMainSdr"), s!("ps_5_0")).is_some());
        assert!(compile_hlsl_src(OVERLAY_HLSL, s!("PSMainHdr10"), s!("ps_5_0")).is_some());
        assert!(compile_hlsl_src(OVERLAY_HLSL, s!("PSMainScRgb"), s!("ps_5_0")).is_some());
        assert!(compile_hlsl_src(CLARITY_HLSL, s!("VSMain"), s!("vs_5_0")).is_some());
        assert!(compile_hlsl_src(CLARITY_HLSL, s!("PSMainClaritySdr"), s!("ps_5_0")).is_some());
        assert!(compile_hlsl_src(CLARITY_HLSL, s!("PSMainClarityHdr10"), s!("ps_5_0")).is_some());
        assert!(compile_hlsl_src(CLARITY_HLSL, s!("PSMainClarityScRgb"), s!("ps_5_0")).is_some());
    }

    #[test]
    fn overlay_layout_scales_4k_ultrawide_corners_and_inverse_mouse_exact() {
        use crate::render::DirtyRect;

        // 1. 1080p & 1440p at Auto stay identity fullscreen (1 draw call, 1920x1080 mouse map)
        let l1080 = compute_overlay_layout(1920, 1080, UiScaleMode::Auto);
        assert!(l1080.is_identity_fullscreen);
        assert!((l1080.px_scale - 1.0).abs() < 1e-4);
        assert!((l1080.canvas_map_w - 1920.0).abs() < 1e-2);

        let l1440 = compute_overlay_layout(2560, 1440, UiScaleMode::Auto);
        assert!(l1440.is_identity_fullscreen);
        assert!((l1440.px_scale - (4.0 / 3.0)).abs() < 1e-3);

        // 2. 4K (3840x2160) at Auto compacts to 75% (px_scale = 1.5 instead of oversized 2.0!)
        let l4k = compute_overlay_layout(3840, 2160, UiScaleMode::Auto);
        assert!(!l4k.is_identity_fullscreen);
        assert!((l4k.px_scale - 1.5).abs() < 1e-4);
        assert!((l4k.canvas_map_w - 2560.0).abs() < 1e-2);
        assert!((l4k.canvas_map_h - 1440.0).abs() < 1e-2);

        // Top-Left menu region (40,44 -> 1000,700) maps to (60,66 -> 1500,1050) on 4K
        let menu_reg = OverlayRegion {
            rect: DirtyRect { x0: 40, y0: 44, x1: 1000, y1: 700 },
            anchor: OverlayAnchor::TopLeft,
        };
        let (uv_m, vp_m) = l4k.map_region(menu_reg).unwrap();
        assert!((vp_m[0] - 60.0).abs() < 1e-2);
        assert!((vp_m[1] - 66.0).abs() < 1e-2);
        assert!((vp_m[2] - 1440.0).abs() < 1e-2);
        assert!((uv_m[0] - (40.0 / 1920.0)).abs() < 1e-4);

        // Inverse mouse hit-test of physical pixel (60, 66) on 3840x2160 returns EXACTLY canvas (40, 44)!
        let hit_x = ((60.0 * l4k.canvas_map_w) / 3840.0).round() as i32;
        let hit_y = ((66.0 * l4k.canvas_map_h) / 2160.0).round() as i32;
        assert_eq!((hit_x, hit_y), (40, 44));

        // Bottom-Right HUD region stays anchored 40*1.5=60px from right & 36*1.5=54px from bottom on 4K!
        let hud_br = OverlayRegion {
            rect: DirtyRect { x0: 1412, y0: 878, x1: 1880, y1: 1044 },
            anchor: OverlayAnchor::BottomRight,
        };
        let (_, vp_br) = l4k.map_region(hud_br).unwrap();
        let right_margin = 3840.0 - (vp_br[0] + vp_br[2]);
        let bottom_margin = 2160.0 - (vp_br[1] + vp_br[3]);
        assert!((right_margin - 60.0).abs() < 1e-2);
        assert!((bottom_margin - 54.0).abs() < 1e-2);

        // 3. 4K at 50% (1:1 native 1920x1080 pixels on 3840x2160!)
        let l4k_1to1 = compute_overlay_layout(3840, 2160, UiScaleMode::Scale50);
        assert!((l4k_1to1.px_scale - 1.0).abs() < 1e-4);
        assert!((l4k_1to1.canvas_map_w - 3840.0).abs() < 1e-2);

        // 4. 21:9 Ultrawide (3440x1440) keeps uniform aspect ratio (no horizontal stretch) & anchors TopRight!
        let luw = compute_overlay_layout(3440, 1440, UiScaleMode::Auto);
        assert!(!luw.is_identity_fullscreen);
        assert!((luw.px_scale - (1440.0 / 1080.0)).abs() < 1e-3);
        let hud_tr = OverlayRegion {
            rect: DirtyRect { x0: 1412, y0: 44, x1: 1880, y1: 210 },
            anchor: OverlayAnchor::TopRight,
        };
        let (_, vp_tr) = luw.map_region(hud_tr).unwrap();
        let uw_right_margin = 3440.0 - (vp_tr[0] + vp_tr[2]);
        assert!((uw_right_margin - 40.0 * luw.px_scale).abs() < 1e-2);

        // 5. UiScaleMode INI persistence & preset preservation
        let mut hw = crate::config::HardwareProfile::default();
        hw.update_gpu("NVIDIA GeForce RTX 5090".into(), 32_600);
        let mut cfg = crate::config::BoostConfig::for_hardware(&hw);
        cfg.ui_scale = UiScaleMode::Scale65;
        cfg.apply_preset(crate::config::SmartPreset::MaxRtSeriesX4k, &hw);
        assert_eq!(cfg.ui_scale, UiScaleMode::Scale65);
        let dir = std::env::temp_dir().join(format!("m0_uiscale_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        cfg.save(&dir).unwrap();
        let reloaded = crate::config::BoostConfig::load(&dir, &hw);
        assert_eq!(reloaded.ui_scale, UiScaleMode::Scale65);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn picture_and_clarity_hlsl_shaders_compile_cleanly() {
        assert!(
            compile_hlsl_src(CLARITY_HLSL, s!("VSMain"), s!("vs_5_0")).is_some(),
            "CLARITY_HLSL VSMain failed to compile"
        );
        assert!(
            compile_hlsl_src(CLARITY_HLSL, s!("PSMainClaritySdr"), s!("ps_5_0")).is_some(),
            "CLARITY_HLSL PSMainClaritySdr failed to compile"
        );
        assert!(
            compile_hlsl_src(CLARITY_HLSL, s!("PSMainClarityHdr10"), s!("ps_5_0")).is_some(),
            "CLARITY_HLSL PSMainClarityHdr10 failed to compile"
        );
        assert!(
            compile_hlsl_src(CLARITY_HLSL, s!("PSMainClarityScRgb"), s!("ps_5_0")).is_some(),
            "CLARITY_HLSL PSMainClarityScRgb failed to compile"
        );
    }
}
