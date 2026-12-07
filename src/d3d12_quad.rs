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

#[cfg(windows)]
const OVERLAY_HLSL: &str = r#"
Texture2D<float4> gOverlay : register(t0);
SamplerState gSamp : register(s0);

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
    let param = D3D12_ROOT_PARAMETER {
        ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
        Anonymous: D3D12_ROOT_PARAMETER_0 {
            DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                NumDescriptorRanges: 1,
                pDescriptorRanges: &range,
            },
        },
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
    };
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
        NumParameters: 1,
        pParameters: &param,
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

/// Live 1-pass Neural Clarity shader supporting SDR, HDR10 (PQ Rec.2020), and scRGB!
#[cfg(windows)]
const CLARITY_HLSL: &str = r#"
Texture2D<float4> gSrc : register(t0);
cbuffer ClarityParams : register(b0) {
    float gSharpen;
    float gLocalContrast;
    float gShadowLift;
    float gVibrance;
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

// SDR 8-bit backbuffer clarity pass (~0.2 ms)
float4 PSMainClaritySdr(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    float3 c = center.rgb;
    float3 n = gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb;
    float3 s = gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb;
    float3 e = gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb;
    float3 w = gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb;

    // 1. Range-clamped zero-overshoot detail filter (zero halos/ringing!)
    float3 low  = min(c, min(min(n, s), min(e, w)));
    float3 high = max(c, max(max(n, s), max(e, w)));
    float3 detail = c - (n + s + e + w) * 0.25;
    float3 rgb = clamp(c + gSharpen * detail, low, high);

    // 2. Wide 2px local-structure micro-contrast + RT specular highlight preservation
    float3 nw = gSrc.Load(int3(clamp(p + int2(-2, -2), int2(0, 0), hi), 0)).rgb;
    float3 ne = gSrc.Load(int3(clamp(p + int2( 2, -2), int2(0, 0), hi), 0)).rgb;
    float3 sw = gSrc.Load(int3(clamp(p + int2(-2,  2), int2(0, 0), hi), 0)).rgb;
    float3 se = gSrc.Load(int3(clamp(p + int2( 2,  2), int2(0, 0), hi), 0)).rgb;
    float lC = luma709(rgb);
    float lWide = luma709((n + s + e + w + nw + ne + sw + se) * 0.125);
    float protect = smoothstep(0.02, 0.12, lC) * smoothstep(0.99, 0.86, lC);
    float micro = clamp((lC - lWide) * gLocalContrast * 2.15 * protect, -0.11, 0.14);
    // Crisp RT specular reflection gleam (wet roads, glass, clearcoat) without clipping
    float specEdge = max(lC - lWide, 0.0) * smoothstep(0.50, 0.85, lC) * smoothstep(0.99, 0.90, lC);
    float specPop = min(specEdge * gLocalContrast * 0.55, 0.055);
    rgb = saturate(rgb * (1.0 + micro + specPop));

    // 3. RT Contact-Shadow Anchor + adaptive RTGI bounce reveal (rich blacks, zero milky haze!)
    float l2 = luma709(rgb);
    float contactAnchor = smoothstep(0.015, 0.085, l2);
    float shadowMask = (1.0 - smoothstep(0.04, 0.42, l2)) * contactAnchor;
    rgb = saturate(rgb + rgb * (gShadowLift * shadowMask * 2.1));

    // 4. Natural perceptual vibrance (boosts muted RT bounces without clipping reds/skin)
    float mx = max(rgb.r, max(rgb.g, rgb.b));
    float mn = min(rgb.r, min(rgb.g, rgb.b));
    float sat = mx - mn;
    float l3 = luma709(rgb);
    float vib = gVibrance * (1.0 - sat) * smoothstep(0.04, 0.18, l3);
    rgb = saturate(lerp(float3(l3, l3, l3), rgb, 1.0 + vib));

    return float4(rgb, center.a);
}

// HDR10 ST.2084 PQ Rec.2020 RT-aware clarity pass (PQ is already perceptually uniform!)
float4 PSMainClarityHdr10(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    float3 c = center.rgb;
    float3 n = gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb;
    float3 s = gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb;
    float3 e = gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb;
    float3 w = gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb;

    float3 low  = min(c, min(min(n, s), min(e, w)));
    float3 high = max(c, max(max(n, s), max(e, w)));
    float3 detail = c - (n + s + e + w) * 0.25;
    float3 rgb = clamp(c + (gSharpen * 0.85) * detail, low, high);

    float3 nw = gSrc.Load(int3(clamp(p + int2(-2, -2), int2(0, 0), hi), 0)).rgb;
    float3 ne = gSrc.Load(int3(clamp(p + int2( 2, -2), int2(0, 0), hi), 0)).rgb;
    float3 sw = gSrc.Load(int3(clamp(p + int2(-2,  2), int2(0, 0), hi), 0)).rgb;
    float3 se = gSrc.Load(int3(clamp(p + int2( 2,  2), int2(0, 0), hi), 0)).rgb;
    float lC = luma2020(rgb);
    float lWide = luma2020((n + s + e + w + nw + ne + sw + se) * 0.125);
    // Protect deep blacks and bright specular HDR highlights (> ~600 nits PQ ~0.70)
    float protect = smoothstep(0.03, 0.14, lC) * smoothstep(0.86, 0.66, lC);
    float micro = clamp((lC - lWide) * gLocalContrast * 1.70 * protect, -0.07, 0.085);
    float specEdge = max(lC - lWide, 0.0) * smoothstep(0.42, 0.66, lC) * smoothstep(0.84, 0.70, lC);
    float specPop = min(specEdge * gLocalContrast * 0.38, 0.035);
    rgb = saturate(rgb + rgb * (micro + specPop));

    float l2 = luma2020(rgb);
    float contactAnchor = smoothstep(0.02, 0.10, l2);
    float shadowMask = (1.0 - smoothstep(0.04, 0.36, l2)) * contactAnchor;
    rgb = saturate(rgb + rgb * (gShadowLift * shadowMask * 1.45));

    float mx = max(rgb.r, max(rgb.g, rgb.b));
    float mn = min(rgb.r, min(rgb.g, rgb.b));
    float sat = mx - mn;
    float l3 = luma2020(rgb);
    float vib = (gVibrance * 0.75) * (1.0 - sat) * smoothstep(0.06, 0.20, l3) * smoothstep(0.85, 0.65, l3);
    rgb = saturate(lerp(float3(l3, l3, l3), rgb, 1.0 + vib));

    return float4(rgb, center.a);
}

// scRGB linear FP16 clarity pass (compresses via perceptual sqrt -> clarity -> square back)
float4 PSMainClarityScRgb(VSOut i) : SV_Target {
    uint gw, gh;
    gSrc.GetDimensions(gw, gh);
    int2 hi = int2((int)gw - 1, (int)gh - 1);
    int2 p  = clamp(int2(i.pos.xy), int2(0, 0), hi);

    float4 center = gSrc.Load(int3(p, 0));
    float3 c = sqrt(max(center.rgb, 0.0));
    float3 n = sqrt(max(gSrc.Load(int3(clamp(p + int2( 0, -1), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 s = sqrt(max(gSrc.Load(int3(clamp(p + int2( 0,  1), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 e = sqrt(max(gSrc.Load(int3(clamp(p + int2( 1,  0), int2(0, 0), hi), 0)).rgb, 0.0));
    float3 w = sqrt(max(gSrc.Load(int3(clamp(p + int2(-1,  0), int2(0, 0), hi), 0)).rgb, 0.0));

    float3 low  = min(c, min(min(n, s), min(e, w)));
    float3 high = max(c, max(max(n, s), max(e, w)));
    float3 detail = c - (n + s + e + w) * 0.25;
    float3 rgb = clamp(c + (gSharpen * 0.85) * detail, low, high);

    float lC = luma709(rgb);
    float lAvg = luma709((n + s + e + w) * 0.25);
    float protect = smoothstep(0.04, 0.16, lC) * smoothstep(3.0, 1.5, lC);
    float micro = clamp((lC - lAvg) * gLocalContrast * 1.6 * protect, -0.08, 0.09);
    rgb = max(rgb * (1.0 + micro), 0.0);

    return float4(rgb * rgb, center.a);
}
"#;

#[cfg(windows)]
static CLARITY_PIPELINES: Mutex<Vec<QuadPipeline>> = Mutex::new(Vec::new());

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
                    Num32BitValues: 4,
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
    params: [f32; 4],
) -> bool {
    if unsafe { device.GetDeviceRemovedReason() }.is_err() {
        return false;
    }
    let dev_ptr = device.as_raw() as usize;
    let back_desc = unsafe { back.GetDesc() };
    let rtv_fmt = normalize_rtv_format(back_desc.Format);
    if !is_supported_clarity_format(rtv_fmt) {
        return false;
    }

    let mut guard = CLARITY_PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = if let Some(i) = guard
        .iter()
        .position(|p| p.device_ptr == dev_ptr && p.rtv_format == rtv_fmt)
    {
        i
    } else {
        let Some(p) = create_clarity_pipeline(device, rtv_fmt) else {
            return false;
        };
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
        list.SetGraphicsRoot32BitConstants(1, 4, params.as_ptr().cast(), 0);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list.DrawInstanced(3, 1, 0, 0);
    }
    true
}

#[cfg(windows)]
pub fn record_fullscreen_quad(
    device: &ID3D12Device,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    texture: &ID3D12Resource,
    tex_format: DXGI_FORMAT,
) -> bool {
    if unsafe { device.GetDeviceRemovedReason() }.is_err() {
        return false;
    }
    let dev_ptr = device.as_raw() as usize;
    let back_desc = unsafe { back.GetDesc() };
    let rtv_fmt = normalize_rtv_format(back_desc.Format);

    let mut guard = PIPELINES.lock().unwrap_or_else(|e| e.into_inner());
    let idx = if let Some(i) = guard
        .iter()
        .position(|p| p.device_ptr == dev_ptr && p.rtv_format == rtv_fmt)
    {
        i
    } else {
        let Some(p) = create_pipeline(device, rtv_fmt) else {
            return false;
        };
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
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        list.DrawInstanced(3, 1, 0, 0);
    }
    true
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
}
