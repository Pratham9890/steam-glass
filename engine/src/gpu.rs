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

pub struct Desk {
    pub monitor: HMONITOR,
    pub ready: bool,
    area: RECT,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    dup: IDXGIOutputDuplication,
    /// Small versions included, they are the blur.
    picture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    /// What Windows handed over last, compared with `picture`.
    next: ID3D11Texture2D,
    next_view: ID3D11ShaderResourceView,
    nothing: ID3D11RenderTargetView,
    query: ID3D11Query,
    vs_all: ID3D11VertexShader,
    vs_sheet: ID3D11VertexShader,
    ps_changed: ID3D11PixelShader,
    ps_sheet: ID3D11PixelShader,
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
            let dup = output.DuplicateOutput(&device)?;
            let (w, h) = ((area.right - area.left) as u32, (area.bottom - area.top) as u32);
            let texture = |mips: u32, misc: u32| -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
                let desc = D3D11_TEXTURE2D_DESC {
                    Width: w, Height: h, MipLevels: mips, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, CPUAccessFlags: 0, MiscFlags: misc,
                };
                let (mut t, mut v) = (None, None);
                device.CreateTexture2D(&desc, None, Some(&mut t))?;
                let t: ID3D11Texture2D = t.unwrap();
                device.CreateShaderResourceView(&t, None, Some(&mut v))?;
                Ok((t, v.unwrap()))
            };
            let (picture, view) = texture(8, D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32)?;
            let (next, next_view) = texture(1, 0)?;
            let (scrap, _) = texture(1, 0)?;
            let mut nothing = None;
            device.CreateRenderTargetView(&scrap, None, Some(&mut nothing))?;
            let mut query = None;
            device.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_OCCLUSION_PREDICATE, MiscFlags: 0 }, Some(&mut query))?;
            let (mut va, mut vs, mut pc, mut ps) = (None, None, None, None);
            device.CreateVertexShader(&compile(s!("vs_all"), s!("vs_5_0"))?, None, Some(&mut va))?;
            device.CreateVertexShader(&compile(s!("vs_sheet"), s!("vs_5_0"))?, None, Some(&mut vs))?;
            device.CreatePixelShader(&compile(s!("ps_changed"), s!("ps_5_0"))?, None, Some(&mut pc))?;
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
            Ok(Self {
                monitor, ready: false, area, device, ctx, dup, picture, view, next, next_view, nothing: nothing.unwrap(),
                query: query.unwrap(), vs_all: va.unwrap(), vs_sheet: vs.unwrap(), ps_changed: pc.unwrap(), ps_sheet: ps.unwrap(),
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

    /// Takes the newest desktop. `true` if it changed near one of `areas`.
    /// Waits a moment if nothing happens, so the loop needs no clock.
    pub fn update(&mut self, areas: &[RECT]) -> Result<bool> {
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut res = None;
            match self.dup.AcquireNextFrame(8, &mut info, &mut res) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                Err(e) => return Err(e),
            }
            if info.LastPresentTime == 0 {
                self.dup.ReleaseFrame()?;
                return Ok(false);
            }
            let tex: ID3D11Texture2D = res.unwrap().cast()?;
            self.ctx.CopyResource(&self.next, &tex);
            drop(tex);
            self.dup.ReleaseFrame()?;
            // Windows reports a change each time the glass itself is drawn.
            // Without comparing, it would wake itself up for ever.
            if self.ready && !self.changed(areas) {
                return Ok(false);
            }
            self.ctx.CopySubresourceRegion(&self.picture, 0, 0, 0, 0, &self.next, 0, None);
            self.ctx.GenerateMips(&self.view);
            self.ready = true;
            Ok(true)
        }
    }

    unsafe fn changed(&self, areas: &[RECT]) -> bool {
        let (w, h) = self.size();
        self.ctx.VSSetShader(&self.vs_all, None);
        self.ctx.PSSetShader(&self.ps_changed, None);
        self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.ctx.Begin(&self.query);
        for r in areas {
            let at = RECT {
                left: (r.left - self.area.left - 32).max(0), top: (r.top - self.area.top - 32).max(0),
                right: (r.right - self.area.left + 32).min(w), bottom: (r.bottom - self.area.top + 32).min(h),
            };
            self.target(&self.nothing, at);
            self.ctx.PSSetShaderResources(0, Some(&[Some(self.next_view.clone()), Some(self.view.clone())]));
            self.ctx.Draw(3, 0);
        }
        self.ctx.End(&self.query);
        self.ctx.PSSetShaderResources(0, Some(&[None, None]));
        let mut any = BOOL(1);
        for _ in 0..2000 {
            // S_FALSE, which counts as Ok here, leaves the value as it is.
            any = BOOL(-1);
            let _ = self.ctx.GetData(&self.query, Some(&mut any as *mut _ as _), 4, 0);
            if any.0 != -1 {
                break;
            }
            std::thread::yield_now();
        }
        any.0 != 0
    }
}

pub struct Pane {
    pub target: HWND,
    hwnd: HWND,
    swap: IDXGISwapChain1,
    buffer: ID3D11Buffer,
    last: Params,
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
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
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
            Ok(Self { target, hwnd, swap, buffer: buffer.unwrap(), last: Params::default(), _comp: (comp, ct, visual) })
        }
    }

    /// Lets the glass be seen in screenshots. Only with a held picture, as it
    /// would see itself otherwise.
    pub fn show_in_capture(&self) {
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, WDA_NONE);
        }
    }

    pub fn draw(&mut self, d: &Desk, t: &Target, fresh: bool, shot: Option<&str>) -> Result<bool> {
        unsafe {
            // Right below its window, whatever was clicked.
            if GetWindow(t.hwnd, GW_HWNDNEXT).ok() != Some(self.hwnd) || !IsWindowVisible(self.hwnd).as_bool() {
                let _ = SetWindowPos(self.hwnd, t.hwnd, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER);
            }
            let (w, h) = d.size();
            let (x, y) = (d.area.left as f32, d.area.top as f32);
            let k = t.ppp;
            let p = Params {
                rect: [t.rect.left as f32 - x, t.rect.top as f32 - y, t.rect.right as f32 - x, t.rect.bottom as f32 - y],
                screen: [w as f32, h as f32],
                // A continuous corner that looks like a round one of 14 or 26 points.
                radius: if t.zoomed { 0.0 } else { 1.35 * k * if t.menu { 14.0 } else { 26.0 } },
                power: 2.83,
                // The sheet of rust-glass: bend 110 within 56, blur 3.5.
                bend: if t.menu { 34.0 } else { 110.0 } * k, edge: if t.menu { 26.0 } else { 56.0 } * k, outer: 5.0 * k, outer_edge: 5.0 * k,
                dispersion: 0.096, blur: if t.menu { 12.5 } else { 3.5 } * k, lo: 0.02, hi: if t.menu { 0.36 } else { 0.62 }, saturation: 1.35, rim: 0.9, ppp: k,
                shadow: if t.zoomed { 0.0 } else { 0.3 },
            };
            if !fresh && p == self.last && shot.is_none() {
                return Ok(false);
            }
            self.last = p;
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let mut rtv = None;
            d.device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
            let rtv = rtv.unwrap();
            d.ctx.UpdateSubresource(&self.buffer, 0, None, &p as *const _ as _, 0, 0);
            d.target(&rtv, RECT { left: 0, top: 0, right: w, bottom: h });
            d.ctx.ClearRenderTargetView(&rtv, &[0.0; 4]);
            d.ctx.VSSetShader(&d.vs_sheet, None);
            d.ctx.PSSetShader(&d.ps_sheet, None);
            d.ctx.VSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
            d.ctx.PSSetConstantBuffers(0, Some(&[Some(self.buffer.clone())]));
            d.ctx.PSSetShaderResources(0, Some(&[Some(d.view.clone())]));
            d.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            d.ctx.Draw(4, 0);
            d.ctx.PSSetShaderResources(0, Some(&[None]));
            d.ctx.OMSetRenderTargets(None, None);
            if let Some(file) = shot {
                save(d, &back, file)?;
            }
            self.swap.Present(1, DXGI_PRESENT(0)).ok()?;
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
