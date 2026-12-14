//! Per-swapchain 4-slot ring-buffered partial `D3D12_BOX` overlay uploader,
//! SDR/HDR10/scRGB clarity copy helper, PNG snapshot writer, and Win32 preview window.

use std::path::Path;

#[cfg(windows)]
use windows::Win32::Graphics::Direct3D12::*;
#[cfg(windows)]
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};

use crate::config::UiScaleMode;
use crate::d3d12_quad;
use crate::render::{CANVAS_H, CANVAS_W, DirtyRect, OverlayRegion};

#[cfg(windows)]
const UPLOAD_SLOTS: usize = 4;

#[cfg(windows)]
pub struct OverlayUploadState {
    tex: ID3D12Resource,
    uploads: [ID3D12Resource; UPLOAD_SLOTS],
    mapped: [*mut u8; UPLOAD_SLOTS],
    tex_initialized: bool,
    pending_first_init: bool,
    clarity_tex: Option<(ID3D12Resource, u32, u32, DXGI_FORMAT)>,
    clarity_initialized: bool,
    pending_clarity_init: bool,
}

#[cfg(windows)]
unsafe impl Send for OverlayUploadState {}

#[cfg(windows)]
impl Drop for OverlayUploadState {
    fn drop(&mut self) {
        for up in &self.uploads {
            unsafe {
                up.Unmap(0, None);
            }
        }
    }
}

#[cfg(windows)]
fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}

#[cfg(windows)]
impl OverlayUploadState {
    pub fn new(device: &ID3D12Device) -> Option<Self> {
        let row_pitch = align_up(CANVAS_W * 4, D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
        let upload_bytes = (row_pitch * CANVAS_H) as u64;

        let def_heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_DEFAULT,
            ..Default::default()
        };
        let tex_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Alignment: 0,
            Width: CANVAS_W as u64,
            Height: CANVAS_H as u32,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        };

        let mut tex_opt: Option<ID3D12Resource> = None;
        unsafe {
            device
                .CreateCommittedResource(
                    &def_heap,
                    D3D12_HEAP_FLAG_NONE,
                    &tex_desc,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    None,
                    &mut tex_opt,
                )
                .ok()?;
        }
        let tex = tex_opt?;

        let up_heap = D3D12_HEAP_PROPERTIES {
            Type: D3D12_HEAP_TYPE_UPLOAD,
            ..Default::default()
        };
        let up_desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
            Alignment: 0,
            Width: upload_bytes,
            Height: 1,
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: DXGI_FORMAT(0),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
            Flags: D3D12_RESOURCE_FLAG_NONE,
        };

        let mut uploads_vec = Vec::with_capacity(UPLOAD_SLOTS);
        let mut mapped_arr = [std::ptr::null_mut::<u8>(); UPLOAD_SLOTS];
        for slot in 0..UPLOAD_SLOTS {
            let mut buf_opt: Option<ID3D12Resource> = None;
            unsafe {
                device
                    .CreateCommittedResource(
                        &up_heap,
                        D3D12_HEAP_FLAG_NONE,
                        &up_desc,
                        D3D12_RESOURCE_STATE_GENERIC_READ,
                        None,
                        &mut buf_opt,
                    )
                    .ok()?;
            }
            let buf = buf_opt?;
            let mut ptr = std::ptr::null_mut();
            unsafe {
                buf.Map(0, None, Some(&mut ptr)).ok()?;
            }
            mapped_arr[slot] = ptr.cast::<u8>();
            uploads_vec.push(buf);
        }
        let uploads: [ID3D12Resource; UPLOAD_SLOTS] = uploads_vec.try_into().ok()?;

        Some(Self {
            tex,
            uploads,
            mapped: mapped_arr,
            tex_initialized: false,
            pending_first_init: false,
            clarity_tex: None,
            clarity_initialized: false,
            pending_clarity_init: false,
        })
    }

    /// Returns `true` if an existing `clarity_tex` must be dropped and recreated (resolution or
    /// HDR format changed), so the caller drains the command queue (`wait_idle`) beforehand and
    /// never frees a texture that is still in-flight on AMD/NVIDIA/Intel GPUs.
    pub fn needs_clarity_realloc(&self, back: &ID3D12Resource) -> bool {
        let back_desc = unsafe { back.GetDesc() };
        let rtv_fmt = d3d12_quad::normalize_rtv_format(back_desc.Format);
        if back_desc.Width == 0
            || back_desc.Height == 0
            || !d3d12_quad::is_supported_clarity_format(rtv_fmt)
        {
            return false;
        }
        let bw = back_desc.Width as u32;
        let bh = back_desc.Height;
        self.clarity_tex
            .as_ref()
            .is_some_and(|(_, w, h, f)| *w != bw || *h != bh || *f != rtv_fmt)
    }

    pub fn record_clarity_pass(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        params: [f32; 12],
    ) -> (bool, bool) {
        self.pending_clarity_init = false;
        let back_desc = unsafe { back.GetDesc() };
        let rtv_fmt = d3d12_quad::normalize_rtv_format(back_desc.Format);
        if back_desc.Width == 0
            || back_desc.Height == 0
            || !d3d12_quad::is_supported_clarity_format(rtv_fmt)
        {
            return (false, false);
        }
        let bw = back_desc.Width as u32;
        let bh = back_desc.Height;
        let need_new = self
            .clarity_tex
            .as_ref()
            .is_none_or(|(_, w, h, f)| *w != bw || *h != bh || *f != rtv_fmt);
        if need_new {
            let def_heap = D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_DEFAULT,
                ..Default::default()
            };
            let tex_desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Alignment: 0,
                Width: u64::from(bw),
                Height: bh,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: rtv_fmt,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
                Flags: D3D12_RESOURCE_FLAG_NONE,
            };
            let mut copy_opt: Option<ID3D12Resource> = None;
            if unsafe {
                device.CreateCommittedResource(
                    &def_heap,
                    D3D12_HEAP_FLAG_NONE,
                    &tex_desc,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    None,
                    &mut copy_opt,
                )
            }
            .is_err()
            {
                return (false, false);
            }
            let Some(copy_tex) = copy_opt else {
                return (false, false);
            };
            self.clarity_tex = Some((copy_tex, bw, bh, rtv_fmt));
            self.clarity_initialized = false;
        }
        let Some((ref copy_tex, _, _, _)) = self.clarity_tex else {
            return (false, false);
        };

        unsafe {
            let b_back_copy = tex_barrier(
                back,
                D3D12_RESOURCE_STATE_PRESENT,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
            );
            if self.clarity_initialized {
                let b_src_copy = tex_barrier(
                    copy_tex,
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                );
                list.ResourceBarrier(&[b_back_copy, b_src_copy]);
            } else {
                list.ResourceBarrier(&[b_back_copy]);
            }

            list.CopyResource(copy_tex, back);

            let b_back_rt = tex_barrier(
                back,
                D3D12_RESOURCE_STATE_COPY_SOURCE,
                D3D12_RESOURCE_STATE_RENDER_TARGET,
            );
            let b_src_srv = tex_barrier(
                copy_tex,
                D3D12_RESOURCE_STATE_COPY_DEST,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
            );
            list.ResourceBarrier(&[b_back_rt, b_src_srv]);
        }
        if !self.clarity_initialized {
            self.pending_clarity_init = true;
        }
        let drew = d3d12_quad::record_neural_clarity(device, list, back, copy_tex, rtv_fmt, params);
        (true, drew)
    }

    pub fn record_upload_and_draw(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        back: &ID3D12Resource,
        pixels: &[u32],
        dirty: Option<DirtyRect>,
        regions: &[OverlayRegion],
        scale_mode: UiScaleMode,
        slot: usize,
    ) -> (bool, f32, f32) {
        self.pending_first_init = false;
        let upload_box = if !self.tex_initialized {
            Some(DirtyRect {
                x0: 0,
                y0: 0,
                x1: CANVAS_W as u32,
                y1: CANVAS_H as u32,
            })
        } else {
            dirty.filter(|d| !d.is_empty())
        };

        if upload_box.is_none() && regions.is_empty() {
            let back_desc = unsafe { back.GetDesc() };
            let layout = d3d12_quad::compute_overlay_layout(
                back_desc.Width as u32,
                back_desc.Height,
                scale_mode,
            );
            return (false, layout.canvas_map_w, layout.canvas_map_h);
        }

        if let Some(d) = upload_box {
            let slot = slot % UPLOAD_SLOTS;

            let w = (d.x1 - d.x0) as usize;
            let h = (d.y1 - d.y0) as usize;
            let sub_pitch = align_up(w * 4, D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);

            unsafe {
                let dst_base = self.mapped[slot];
                for row in 0..h {
                    let src_y = d.y0 as usize + row;
                    let src_off = src_y * CANVAS_W + d.x0 as usize;
                    let src_ptr = pixels.as_ptr().add(src_off).cast::<u8>();
                    let dst_ptr = dst_base.add(row * sub_pitch);
                    std::ptr::copy_nonoverlapping(src_ptr, dst_ptr, w * 4);
                }

                if self.tex_initialized {
                    let b_to_copy = tex_barrier(
                        &self.tex,
                        D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                        D3D12_RESOURCE_STATE_COPY_DEST,
                    );
                    list.ResourceBarrier(&[b_to_copy]);
                }

                let dst_loc = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(self.tex.clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        SubresourceIndex: 0,
                    },
                };
                let src_loc = D3D12_TEXTURE_COPY_LOCATION {
                    pResource: std::mem::ManuallyDrop::new(Some(self.uploads[slot].clone())),
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                                Width: w as u32,
                                Height: h as u32,
                                Depth: 1,
                                RowPitch: sub_pitch as u32,
                            },
                        },
                    },
                };
                let src_box = D3D12_BOX {
                    left: 0,
                    top: 0,
                    front: 0,
                    right: w as u32,
                    bottom: h as u32,
                    back: 1,
                };
                list.CopyTextureRegion(&dst_loc, d.x0, d.y0, 0, &src_loc, Some(&src_box));
                let mut dst_loc = dst_loc;
                let mut src_loc = src_loc;
                std::mem::ManuallyDrop::drop(&mut dst_loc.pResource);
                std::mem::ManuallyDrop::drop(&mut src_loc.pResource);

                let b_to_srv = tex_barrier(
                    &self.tex,
                    D3D12_RESOURCE_STATE_COPY_DEST,
                    D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                );
                list.ResourceBarrier(&[b_to_srv]);
                if !self.tex_initialized {
                    self.pending_first_init = true;
                }
            }
        }

        if regions.is_empty() {
            let back_desc = unsafe { back.GetDesc() };
            let layout = d3d12_quad::compute_overlay_layout(
                back_desc.Width as u32,
                back_desc.Height,
                scale_mode,
            );
            // Submit the clearing `CopyTextureRegion` without blitting a fullscreen quad onto `back`.
            return (upload_box.is_some(), layout.canvas_map_w, layout.canvas_map_h);
        }

        d3d12_quad::record_overlay_quads(
            device,
            list,
            back,
            &self.tex,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            regions,
            scale_mode,
        )
    }

    pub fn mark_submitted(&mut self) {
        if self.pending_first_init {
            self.tex_initialized = true;
            self.pending_first_init = false;
        }
        if self.pending_clarity_init {
            self.clarity_initialized = true;
            self.pending_clarity_init = false;
        }
    }
}

#[cfg(windows)]
fn tex_barrier(
    res: &ID3D12Resource,
    before: D3D12_RESOURCE_STATES,
    after: D3D12_RESOURCE_STATES,
) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: std::mem::ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: unsafe { std::mem::transmute_copy(res) },
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

pub fn write_preview_png(path: &Path, overlay_bgra: &[u32]) -> std::io::Result<()> {
    let w = CANVAS_W;
    let h = CANVAS_H;
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        let ty = y as f32 / h as f32;
        for x in 0..w {
            let tx = x as f32 / w as f32;
            let bg_r = (18.0 + 38.0 * (1.0 - ty) * (0.4 + 0.6 * tx)) as u32;
            let bg_g = (22.0 + 28.0 * (1.0 - ty)) as u32;
            let bg_b = (36.0 + 54.0 * (1.0 - ty) * (1.0 - 0.3 * tx)) as u32;

            let px = overlay_bgra[y * w + x];
            let sa = (px >> 24) & 0xFF;
            let sr = (px >> 16) & 0xFF;
            let sg = (px >> 8) & 0xFF;
            let sb = px & 0xFF;
            let inv = 255 - sa;
            let r = (sr + (bg_r * inv + 127) / 255).min(255) as u8;
            let g = (sg + (bg_g * inv + 127) / 255).min(255) as u8;
            let b = (sb + (bg_b * inv + 127) / 255).min(255) as u8;
            raw.push(r);
            raw.push(g);
            raw.push(b);
        }
    }

    let mut comp_buf = vec![0u8; raw.len() + raw.len() / 16 + 1024];
    let (compressed, rc) =
        zlib_rs::compress_slice(&mut comp_buf, &raw, zlib_rs::DeflateConfig::new(4));
    if rc != zlib_rs::ReturnCode::Ok {
        return Err(std::io::Error::new(
            std::io::ErrorKind::Other,
            format!("zlib compress_slice failed: {rc:?}"),
        ));
    }
    let mut png = Vec::with_capacity(compressed.len() + 128);
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&(w as u32).to_be_bytes());
    ihdr[4..8].copy_from_slice(&(h as u32).to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 2;
    png_chunk(&mut png, b"IHDR", &ihdr);
    png_chunk(&mut png, b"IDAT", compressed);
    png_chunk(&mut png, b"IEND", &[]);

    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, png)
}

fn png_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = png.len();
    png.extend_from_slice(kind);
    png.extend_from_slice(data);
    let mut crc = !0u32;
    for &b in &png[start..] {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    png.extend_from_slice(&(!crc).to_be_bytes());
}

#[cfg(windows)]
pub fn run_preview_window() {
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, DIB_RGB_COLORS, EndPaint, PAINTSTRUCT,
        SRCCOPY, StretchDIBits,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::w;

    let sample_ms = [
        24.2, 25.0, 23.8, 24.6, 25.5, 24.1, 24.8, 26.0, 24.4, 23.9, 24.0, 25.2, 28.1, 24.0,
        23.5, 24.3, 24.4, 25.7, 24.1, 25.0, 26.2, 24.5, 23.9, 24.8, 25.3, 25.6, 24.9, 23.2,
        24.1, 25.0, 31.4, 25.1, 24.7, 24.5, 23.8, 25.2, 24.0, 24.3, 25.8, 24.6, 24.9, 23.4,
        24.2, 25.5, 24.6, 24.8, 25.2, 24.1, 23.7, 24.4, 25.1, 24.5, 24.0, 25.9, 24.2, 23.6,
    ];
    for &ms in &sample_ms {
        crate::telemetry::push_sample_ms(ms);
    }
    let (ws, commit, free, total) = crate::telemetry::query_process_and_system_ram();
    crate::telemetry::update_memory(
        10_820,
        14_754,
        92,
        ws.max(10_400),
        commit.max(11_100),
        free,
        total,
    );

    crate::init_standalone_preview();

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let to_canvas = |lp: LPARAM| -> (i32, i32) {
            let mx = (lp.0 & 0xFFFF) as i16 as i32;
            let my = ((lp.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut rc = windows::Win32::Foundation::RECT::default();
            let _ = unsafe { GetClientRect(hwnd, &mut rc) };
            let cw = (rc.right - rc.left).max(1);
            let ch = (rc.bottom - rc.top).max(1);
            ((mx * CANVAS_W as i32) / cw, (my * CANVAS_H as i32) / ch)
        };
        match msg {
            WM_KEYDOWN => {
                crate::handle_preview_key(wparam.0 as u32);
                let _ = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let (cx, cy) = to_canvas(lparam);
                crate::on_canvas_mouse_move(cx, cy);
                let _ = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                crate::on_canvas_mouse_up();
                LRESULT(0)
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
                let (cx, cy) = to_canvas(lparam);
                let _ = crate::on_canvas_mouse_click(cx, cy, msg == WM_RBUTTONDOWN);
                let _ = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam.0 >> 16) as u16) as i16 as i32;
                let dir = if delta > 0 { 0x26 } else { 0x28 };
                crate::handle_preview_key(dir);
                let _ = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                LRESULT(0)
            }
            WM_TIMER => {
                crate::tick_preview_frame();
                let _ = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
                let mut rc = windows::Win32::Foundation::RECT::default();
                let _ = unsafe { GetClientRect(hwnd, &mut rc) };
                let cw = (rc.right - rc.left).max(1);
                let ch = (rc.bottom - rc.top).max(1);
                crate::with_rendered_preview_pixels(|pixels| {
                    let bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: CANVAS_W as i32,
                            biHeight: -(CANVAS_H as i32),
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    unsafe {
                        let _ = StretchDIBits(
                            hdc,
                            0,
                            0,
                            cw,
                            ch,
                            0,
                            0,
                            CANVAS_W as i32,
                            CANVAS_H as i32,
                            Some(pixels.as_ptr().cast()),
                            &bmi,
                            DIB_RGB_COLORS,
                            SRCCOPY,
                        );
                    }
                });
                let _ = unsafe { EndPaint(hwnd, &ps) };
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class_name = w!("M0ModMenuPreviewWnd");
        let app_icon = LoadIconW(Some(hinst), windows::core::PCWSTR(1 as *const u16))
            .unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            hIcon: app_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("M0 Mod Menu v1.0.0 — Live Preview (Arrows / Enter / Backspace / Tab / F4 / Insert)"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1360,
            785,
            None,
            None,
            Some(hinst),
            None,
        )
        .expect("CreateWindowExW preview");
        let _ = SetTimer(Some(hwnd), 1, 200, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    crate::shutdown();
}
