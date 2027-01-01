//! The picture of the desktop, and the sheets of glass.

use windows::core::{s, w, Interface, Result, PCSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::area::*;
use crate::link::Spot;
use crate::steam::Target;

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Default)]
struct Params {
    rect: [f32; 4],
    screen: [f32; 2],
    radius: f32,
    power: f32,
    bend: f32,
    edge: f32,
    outer: f32,
    outer_edge: f32,
    dispersion: f32,
    blur: f32,
    lo: f32,
    hi: f32,
    saturation: f32,
    rim: f32,
    ppp: f32,
    shadow: f32,
}

/// How far the glass looks beyond a point, in points: bend, spill and blur.
const REACH: f32 = 190.0;

pub struct Desk {
    pub monitor: HMONITOR,
    /// There is a picture.
    pub ready: bool,
    area: RECT,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    output: IDXGIOutput1,
    /// Closed while nothing of Steam can be seen, so that games run freely.
    dup: Option<IDXGIOutputDuplication>,
    /// The newest desktop, always complete.
    next: ID3D11Texture2D,
    next_view: ID3D11ShaderResourceView,
    nothing: ID3D11RenderTargetView,
    vs_all: ID3D11VertexShader,
    vs_sheet: ID3D11VertexShader,
    ps_changed: ID3D11PixelShader,
    ps_fill: ID3D11PixelShader,
    ps_sheet: ID3D11PixelShader,
    /// Lays a menu over the sheet with smooth corners.
    over: ID3D11BlendState,
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let src = include_str!("glass.hlsl");
    let (mut code, mut errors) = (None, None);
    unsafe {
        let r = D3DCompile(src.as_ptr() as _, src.len(), None, None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut errors));
        let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        if let Err(e) = r {
            let text = errors.as_ref().map(|b| String::from_utf8_lossy(&bytes(b)).into_owned()).unwrap_or_default();
            return Err(windows::core::Error::new(e.code(), text));
        }
        Ok(bytes(&code.unwrap()))
    }
}

impl Desk {
    pub fn new(monitor: HMONITOR) -> Result<Self> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1()?;
            let mut found = None;
            let mut a = 0;
            while let Ok(adapter) = factory.EnumAdapters1(a) {
                let mut o = 0;
                while let Ok(out) = adapter.EnumOutputs(o) {
                    let d = out.GetDesc()?;
                    if d.Monitor == monitor {
                        found = Some((adapter.clone(), out.cast::<IDXGIOutput1>()?, d.DesktopCoordinates));
                    }
                    o += 1;
                }
                a += 1;
            }
            let (adapter, output, area) = found.ok_or(windows::core::Error::from(DXGI_ERROR_NOT_FOUND))?;
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
            let (device, ctx) = (device.unwrap(), ctx.unwrap());
            let size = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
            let (next, next_view) = texture(&device, size, 1)?;
            let (scrap, _) = texture(&device, size, 1)?;
            let mut nothing = None;
            device.CreateRenderTargetView(&scrap, None, Some(&mut nothing))?;
            let (mut va, mut vs, mut pc, mut pf, mut ps) = (None, None, None, None, None);
            device.CreateVertexShader(&compile(s!("vs_all"), s!("vs_5_0"))?, None, Some(&mut va))?;
            device.CreateVertexShader(&compile(s!("vs_sheet"), s!("vs_5_0"))?, None, Some(&mut vs))?;
            device.CreatePixelShader(&compile(s!("ps_changed"), s!("ps_5_0"))?, None, Some(&mut pc))?;
            device.CreatePixelShader(&compile(s!("ps_fill"), s!("ps_5_0"))?, None, Some(&mut pf))?;
            device.CreatePixelShader(&compile(s!("ps_sheet"), s!("ps_5_0"))?, None, Some(&mut ps))?;
            let mut sampler = None;
            let sd = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ..Default::default()
            };
            device.CreateSamplerState(&sd, Some(&mut sampler))?;
            ctx.PSSetSamplers(0, Some(&[sampler]));
            let mut raster = None;
            let rd = D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), ..Default::default() };
            device.CreateRasterizerState(&rd, Some(&mut raster))?;
            ctx.RSSetState(raster.as_ref());
            let mut blend = D3D11_BLEND_DESC::default();
            blend.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(), SrcBlend: D3D11_BLEND_ONE, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA, BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut over = None;
            device.CreateBlendState(&blend, Some(&mut over))?;
            Ok(Self {
                over: over.unwrap(), monitor, ready: false, area, device, ctx, output, dup: None, next, next_view, nothing: nothing.unwrap(),
                vs_all: va.unwrap(), vs_sheet: vs.unwrap(), ps_changed: pc.unwrap(), ps_fill: pf.unwrap(), ps_sheet: ps.unwrap(),
            })
        }
    }

    fn size(&self) -> (i32, i32) {
        (self.area.right - self.area.left, self.area.bottom - self.area.top)
    }

    unsafe fn target(&self, rtv: &ID3D11RenderTargetView, scissor: RECT) {
        let (w, h) = self.size();
        self.ctx.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
        self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
        self.ctx.RSSetScissorRects(Some(&[scissor]));
    }

    fn screen(&self) -> RECT {
        let (w, h) = self.size();
        RECT { left: 0, top: 0, right: w, bottom: h }
    }

    /// Stops looking at the desktop until the next `update`.
    pub fn rest(&mut self) {
        self.dup = None;
    }

    /// Takes the newest desktop. Waits up to `wait` ms for it, `None` if there
    /// was nothing new, else where it may have changed.
    pub fn update(&mut self, wait: u32) -> Result<Option<Vec<RECT>>> {
        unsafe {
            let first = self.dup.is_none();
            if first {
                let now = self.output.GetDesc()?;
                if now.DesktopCoordinates != self.area || now.Monitor != self.monitor {
                    return Err(DXGI_ERROR_NOT_FOUND.into());
                }
                self.dup = Some(self.output.DuplicateOutput(&self.device)?);
            }
            let dup = self.dup.clone().unwrap();
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match dup.AcquireNextFrame(if first { 200 } else { wait }, &mut info, &mut res) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => {
                    // Without its first picture it has to be opened again.
                    if first {
                        self.dup = None;
                    }
                    return Ok(None);
                }
                // A change of resolution, a game in full screen, the lock screen.
                Err(e) => {
                    self.dup = None;
                    return Err(e);
                }
            }
            // Only the pointer moved.
            if info.LastPresentTime == 0 && !first {
                dup.ReleaseFrame()?;
                return Ok(None);
            }
            let rects = if first { vec![self.screen()] } else { changes(&dup, &info, self.screen()) };
            if !rects.is_empty() {
                let tex: ID3D11Texture2D = res.unwrap().cast()?;
                for r in &rects {
                    self.copy(&self.next, &tex, *r);
                }
            }
            dup.ReleaseFrame()?;
            self.ready = true;
            Ok((!rects.is_empty()).then_some(rects))
        }
    }

    unsafe fn copy(&self, to: &ID3D11Texture2D, from: &ID3D11Texture2D, r: RECT) {
        let part = D3D11_BOX { left: r.left as u32, top: r.top as u32, front: 0, right: r.right as u32, bottom: r.bottom as u32, back: 1 };
        self.ctx.CopySubresourceRegion(to, 0, part.left, part.top, 0, from, 0, Some(&part));
    }
}

unsafe fn texture(device: &ID3D11Device, (w, h): (u32, u32), mips: u32) -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w, Height: h, MipLevels: mips, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, CPUAccessFlags: 0,
        MiscFlags: if mips > 1 { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
    };
    let (mut t, mut v) = (None, None);
    device.CreateTexture2D(&desc, None, Some(&mut t))?;
    let t: ID3D11Texture2D = t.unwrap();
    device.CreateShaderResourceView(&t, None, Some(&mut v))?;
    Ok((t, v.unwrap()))
}

/// Where the desktop changed since the last frame.
unsafe fn changes(dup: &IDXGIOutputDuplication, info: &DXGI_OUTDUPL_FRAME_INFO, screen: RECT) -> Vec<RECT> {
    let bytes = info.TotalMetadataBufferSize;
    if bytes == 0 {
        return Vec::new();
    }
    let mut used = 0u32;
    let mut moves = vec![DXGI_OUTDUPL_MOVE_RECT::default(); bytes as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1];
    let mut dirty = vec![RECT::default(); bytes as usize / size_of::<RECT>() + 1];
    if dup.GetFrameMoveRects(bytes, moves.as_mut_ptr(), &mut used).is_err() {
        return vec![screen];
    }
    let n = used as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>();
    let mut out: Vec<RECT> = moves[..n].iter().map(|m| m.DestinationRect).collect();
    if dup.GetFrameDirtyRects(bytes, dirty.as_mut_ptr(), &mut used).is_err() {
        return vec![screen];
    }
    out.extend_from_slice(&dirty[..used as usize / size_of::<RECT>()]);
    let out: Vec<RECT> = out.into_iter().filter_map(|r| clipped(r, screen)).collect();
    if out.len() > 24 { around(&out).into_iter().collect() } else { out }
}

pub struct Pane {
    pub target: HWND,
    hwnd: HWND,
    swap: IDXGISwapChain1,
    buffer: ID3D11Buffer,
    last: Params,
    spots: Vec<Spot>,
    /// The desktop behind this window. Small versions included, they are the
    /// blur. Where another window lies in front it stays as it was before.
    picture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    fill: ID3D11RenderTargetView,
    queries: Vec<ID3D11Query>,
    seen: Option<RECT>,
    before: Vec<RECT>,
    left_out: Vec<RECT>,
    /// What the last frame drew, as the other of the two buffers lacks it.
    drawn: RECT,
    whole: u8,
    _comp: (IDCompositionDevice, IDCompositionTarget, IDCompositionVisual),
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => DefWindowProcW(h, m, w, l),
    }
}

impl Pane {
    pub fn new(d: &Desk, target: HWND) -> Result<Self> {
        unsafe {
            let inst = GetModuleHandleW(None)?;
            let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: w!("SteamGlassPane"), ..Default::default() };
            RegisterClassW(&class);
            let (w, h) = d.size();
            // As large as the monitor and never moved: the glass moves in it.
            let hwnd = CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("SteamGlassPane"), w!("Steam Glass"), WS_POPUP, d.area.left, d.area.top, w, h, None, None, inst, None,
            )?;
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)?;
            let dxgi: IDXGIDevice = d.device.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w as u32, Height: h as u32, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED, ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&d.device, &desc, None)?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let ct = comp.CreateTargetForHwnd(hwnd, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            ct.SetRoot(&visual)?;
            comp.Commit()?;
            let bd = D3D11_BUFFER_DESC { ByteWidth: size_of::<Params>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            let mut buffer = None;
            d.device.CreateBuffer(&bd, None, Some(&mut buffer))?;
            let (picture, view) = texture(&d.device, (w as u32, h as u32), 8)?;
            let mut fill = None;
            d.device.CreateRenderTargetView(&picture, None, Some(&mut fill))?;
            Ok(Self {
                target, hwnd, swap, buffer: buffer.unwrap(), last: Params::default(), spots: Vec::new(), picture, view, fill: fill.unwrap(), queries: Vec::new(),
                seen: None, before: Vec::new(), left_out: Vec::new(), drawn: d.screen(), whole: 2, _comp: (comp, ct, visual),
            })
        }
    }

    /// Lets the glass be seen in screenshots. Only with a held picture, as it
    /// would see itself otherwise.
    pub fn show_in_capture(&self) {
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, WDA_NONE);
        }
    }

    /// Undoes `show_in_capture`.
    pub fn hide_from_capture(&mut self) {
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
        self.stale();
    }

    /// Looks at everything behind the window again at the next `sync`.
    pub fn stale(&mut self) {
        self.seen = self.seen.map(|_| RECT::default());
    }

    /// Brings the picture behind the window up to date, `None` if it was.
    /// `fresh` is where the desktop may be different.
    pub fn sync(&mut self, d: &Desk, t: &Target, fresh: &[RECT]) -> Result<Option<RECT>> {
        unsafe {
            let screen = d.screen();
            let here = |r: &RECT| clipped(moved(*r, -d.area.left, -d.area.top), screen);
            let Some(limit) = here(&grown(t.rect, (REACH * t.ppp) as i32)) else { return Ok(None) };
            // A window that moves may be drawn at its last place or at its new one.
            let now: Vec<RECT> = t.front.iter().filter_map(here).collect();
            let mut front = now.clone();
            front.extend(self.before.iter().filter(|r| !now.contains(r)));
            self.before = now;
            let first = self.seen.is_none();
            let mut rects: Vec<RECT> = if self.seen.is_some_and(|s| covers(s, limit)) { fresh.iter().filter_map(|r| clipped(*r, limit)).collect() } else { vec![limit] };
            self.seen = Some(limit);
            if self.left_out != front {
                rects.extend(self.left_out.iter().filter_map(|r| clipped(*r, limit)));
            }
            let rects = without(rects, &front);
            self.left_out = front;
            if first {
                d.ctx.CopySubresourceRegion(&self.picture, 0, 0, 0, 0, &d.next, 0, None);
                // Nobody knows what is behind a window that was there first.
                for r in &self.left_out {
                    let p = Params { rect: [r.left as f32, r.top as f32, r.right as f32, r.bottom as f32], screen: [screen.right as f32, screen.bottom as f32], ..Default::default() };
                    d.ctx.UpdateSubresource(&self.buffer, 0, None, &p as *const _ as _, 0, 0);
                    d.target(&self.fill, *r);
                    d.ctx.VSSetShader(&d.vs_all, None);
                    d.ctx.PSSetShader(&d.ps_fill, None);
                    d.ctx.PSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
                    d.ctx.PSSetShaderResources(0, Some(&[Some(d.next_view.clone()), None]));
                    d.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    d.ctx.Draw(3, 0);
                }
                d.ctx.OMSetRenderTargets(None, None);
                d.ctx.GenerateMips(&self.view);
                return Ok(Some(screen));
            }
            let mut parts = Vec::new();
            rects.iter().for_each(|r| tiles(*r, 192, &mut parts));
            let parts = self.changed(d, parts)?;
            for r in &parts {
                d.copy(&self.picture, &d.next, *r);
            }
            if !parts.is_empty() {
                d.ctx.GenerateMips(&self.view);
            }
            Ok(around(&parts))
        }
    }

    /// Windows reports a change each time the glass itself is drawn. Without
    /// comparing, it would wake itself up for ever.
    unsafe fn changed(&mut self, d: &Desk, mut parts: Vec<RECT>) -> Result<Vec<RECT>> {
        if parts.is_empty() {
            return Ok(parts);
        }
        while self.queries.len() < parts.len() {
            let mut q = None;
            d.device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_OCCLUSION_PREDICATE, MiscFlags: 0 }, Some(&mut q))?;
            self.queries.push(q.unwrap());
        }
        d.ctx.VSSetShader(&d.vs_all, None);
        d.ctx.PSSetShader(&d.ps_changed, None);
        d.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        d.target(&d.nothing, parts[0]);
        d.ctx.PSSetShaderResources(0, Some(&[Some(d.next_view.clone()), Some(self.view.clone())]));
        for (r, q) in parts.iter().zip(&self.queries) {
            d.ctx.RSSetScissorRects(Some(&[*r]));
            d.ctx.Begin(q);
            d.ctx.Draw(3, 0);
            d.ctx.End(q);
        }
        d.ctx.PSSetShaderResources(0, Some(&[None, None]));
        d.ctx.OMSetRenderTargets(None, None);
        d.ctx.Flush();
        let mut queries = self.queries.iter();
        let mut tries = 0;
        parts.retain(|_| {
            let q = queries.next().unwrap();
            loop {
                // S_FALSE, which counts as Ok here, leaves the value as it is.
                let mut any = BOOL(-1);
                let _ = d.ctx.GetData(q, Some(&mut any as *mut _ as _), 4, D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32);
                if any.0 != -1 || tries > 100 {
                    return any.0 != 0;
                }
                // The graphics card is at work, the processor can sleep.
                tries += 1;
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
        });
        Ok(parts)
    }

    /// Draws the glass, as far as `fresh`, the changed part behind it, reaches.
    pub fn draw(&mut self, d: &Desk, t: &Target, fresh: Option<RECT>, shot: Option<&str>) -> Result<bool> {
        unsafe {
            // Right below its window, whatever was clicked.
            if GetWindow(t.hwnd, GW_HWNDNEXT).ok() != Some(self.hwnd) || !IsWindowVisible(self.hwnd).as_bool() {
                let _ = SetWindowPos(self.hwnd, t.hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
            }
            let (w, h) = d.size();
            let (x, y) = (d.area.left as f32, d.area.top as f32);
            let k = t.ppp;
            let look = crate::look::get();
            let (bend, thick) = (look.bend as f32 * 1.1, look.bend as f32 * 0.4);
            let (soft, hi) = (look.blur as f32 * 0.1, 1.0 - look.dark as f32 / 100.0);
            let over = (hi + 0.04).min(1.0);
            let p = Params {
                rect: [t.rect.left as f32 - x, t.rect.top as f32 - y, t.rect.right as f32 - x, t.rect.bottom as f32 - y],
                screen: [w as f32, h as f32],
                // A continuous corner that looks like a round one of 14 or 26 points.
                radius: if t.zoomed { 0.0 } else { 1.35 * k * if t.menu { 16.0 } else { 26.0 } },
                power: 2.83,
                // The sheet of rust-glass: bend 110 within 56, blur 3.5. Menus
                // keep their blur, or their words could not be read.
                bend: if t.menu { thick } else { bend } * k, edge: if t.menu { 26.0 } else { 56.0 } * k, outer: 5.0 * k, outer_edge: 5.0 * k,
                dispersion: 0.096, blur: if t.menu { 12.5 } else { soft } * k, lo: 0.02, hi: if t.menu { over } else { hi }, saturation: if t.menu { 1.6 } else { 1.35 }, rim: look.rim as f32 / 100.0, ppp: k,
                shadow: if t.zoomed { 0.0 } else { 0.3 },
            };
            let spots = crate::link::menus(&t.title);
            if fresh.is_none() && p == self.last && spots == self.spots && shot.is_none() {
                return Ok(false);
            }
            if p != self.last || spots != self.spots || shot.is_some() {
                // Both buffers still show it at its last place.
                self.whole = 2;
            }
            self.last = p;
            self.spots = spots;
            let part = fresh.and_then(|r| clipped(grown(r, (REACH * k) as i32), d.screen())).filter(|_| self.whole == 0).unwrap_or(d.screen());
            let both = around(&[part, self.drawn]).unwrap();
            self.drawn = part;
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let mut rtv = None;
            d.device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            let rtv = rtv.unwrap();
            d.ctx.UpdateSubresource(&self.buffer, 0, None, &p as *const _ as _, 0, 0);
            d.target(&rtv, both);
            if self.whole > 0 {
                d.ctx.ClearRenderTargetView(&rtv, &[0.0; 4]);
                self.whole -= 1;
            }
            d.ctx.VSSetShader(&d.vs_sheet, None);
            d.ctx.PSSetShader(&d.ps_sheet, None);
            d.ctx.VSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
            d.ctx.PSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
            d.ctx.PSSetShaderResources(0, Some(&[Some(self.view.clone())]));
            d.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            d.ctx.Draw(4, 0);
            // Menus of the page: thicker glass in place of the sheet. Their rim
            // belongs to the page, as it lies over the covers too.
            d.ctx.OMSetBlendState(&d.over, None, u32::MAX);
            for [x, y, w, h, r] in self.spots.iter().map(|s| s.map(|v| v as f32)) {
                let (x, y) = (p.rect[0] + x, p.rect[1] + y);
                let m = Params { rect: [x, y, x + w, y + h], radius: r, power: 2.0, bend: thick * k, edge: 26.0 * k, blur: 12.5 * k, hi: over, saturation: 1.6, rim: 0.0, shadow: 0.0, ..p };
                d.ctx.UpdateSubresource(&self.buffer, 0, None, &m as *const _ as _, 0, 0);
                d.ctx.Draw(4, 0);
            }
            d.ctx.OMSetBlendState(None, None, u32::MAX);
            d.ctx.PSSetShaderResources(0, Some(&[None]));
            d.ctx.OMSetRenderTargets(None, None);
            if let Some(file) = shot {
                save(d, &back, file)?;
            }
            let mut dirty = [both];
            let how = DXGI_PRESENT_PARAMETERS { DirtyRectsCount: 1, pDirtyRects: dirty.as_mut_ptr(), ..Default::default() };
            self.swap.Present1(1, DXGI_PRESENT(0), &how).ok()?;
            Ok(true)
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe fn save(d: &Desk, tex: &ID3D11Texture2D, file: &str) -> Result<()> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    tex.GetDesc(&mut desc);
    (desc.Usage, desc.BindFlags, desc.MiscFlags) = (D3D11_USAGE_STAGING, 0, 0);
    desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    let mut copy = None;
    d.device.CreateTexture2D(&desc, None, Some(&mut copy))?;
    let copy = copy.unwrap();
    d.ctx.CopyResource(&copy, tex);
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    d.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
    let (w, h) = (desc.Width as usize, desc.Height as usize);
    let mut out = Vec::with_capacity(54 + w * h * 4);
    out.extend(b"BM");
    for v in [(54 + w * h * 4) as u32, 0, 54, 40, w as u32, (-(h as i32)) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        out.extend(v.to_le_bytes());
    }
    for y in 0..h {
        out.extend(std::slice::from_raw_parts((map.pData as *const u8).add(y * map.RowPitch as usize), w * 4));
    }
    d.ctx.Unmap(&copy, 0);
    std::fs::write(file, out).map_err(|e| windows::core::Error::new(E_FAIL, e.to_string()))
}
