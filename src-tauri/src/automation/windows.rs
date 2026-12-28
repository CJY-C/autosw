use super::vision::{Frame, Word, H, W};
use crate::{storage::err, Result};
use ::windows::{
    core::{factory, Interface, HSTRING, PWSTR},
    Globalization::Language,
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        Imaging::SoftwareBitmap,
    },
    Media::Ocr::OcrEngine,
    Storage::Streams::{Buffer, DataReader},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dwm::*, Dxgi::IDXGIDevice,
            Gdi::ClientToScreen,
        },
        System::{
            Threading::*,
            WinRT::{
                Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
                Graphics::Capture::IGraphicsCaptureItemInterop, *,
            },
        },
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
use std::{mem::size_of, thread::sleep, time::Duration};

pub struct Apartment;
impl Apartment {
    pub fn new() -> Result<Self> {
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).map_err(err)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}

pub fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetAsyncKeyState(key.0 as i32) < 0 }
}
pub fn hotkeys() -> (bool, bool) {
    (down(VK_F8), down(VK_F12))
}
fn pid(hwnd: HWND) -> u32 {
    let mut p = 0;
    unsafe {
        GetWindowThreadProcessId(hwnd, Some(&mut p));
    }
    p
}
fn is_game(hwnd: HWND) -> Result<bool> {
    unsafe {
        let process =
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid(hwnd)).map_err(err)?;
        let mut path = [0u16; 1024];
        let mut size = path.len() as u32;
        let ok = QueryFullProcessImageNameW(
            process,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(process);
        ok.map_err(err)?;
        Ok(String::from_utf16_lossy(&path[..size as usize])
            .rsplit('\\')
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("SummonersWar.exe")))
    }
}
fn geometry(hwnd: HWND) -> Result<[i32; 4]> {
    unsafe {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r).map_err(err)?;
        let mut o = POINT::default();
        ClientToScreen(hwnd, &mut o).ok().map_err(err)?;
        Ok([o.x, o.y, r.right, r.bottom])
    }
}
pub struct Game {
    hwnd: HWND,
    pid: u32,
    geo: [i32; 4],
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    engine: OcrEngine,
}
impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Game {
    pub fn is_foreground_game() -> bool {
        is_game(unsafe { GetForegroundWindow() }).unwrap_or(false)
    }
    /// Inspect has no input path. Clicking the companion window pauses OCR
    /// until the exact same game is foreground again. All input modes keep
    /// the unconditional focus checks in guard()/read().
    pub fn inspect_frame(&self) -> Result<Option<Frame>> {
        if pid(self.hwnd) != self.pid || down(VK_F12) {
            return Err("游戏窗口已关闭或收到急停".into());
        }
        if unsafe { GetForegroundWindow() } != self.hwnd {
            return Ok(None);
        }
        let frame = self.read(true);
        if unsafe { GetForegroundWindow() } != self.hwnd {
            return Ok(None);
        }
        frame.map(Some)
    }
    pub fn bind() -> Result<Self> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if !is_game(hwnd)? {
                return Err("请在倒计时结束前切到 SummonersWar.exe".into());
            }
            let geo = geometry(hwnd)?;
            let lang = Language::CreateLanguage(&HSTRING::from("zh-Hans-CN")).map_err(err)?;
            let engine = OcrEngine::TryCreateFromLanguage(&lang)
                .map_err(|_| "请安装 Windows 简体中文 OCR 语言包")?;
            let item: GraphicsCaptureItem =
                factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                    .map_err(err)?
                    .CreateForWindow(hwnd)
                    .map_err(err)?;
            let mut gpu = None;
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut gpu),
                None,
                None,
            )
            .map_err(err)?;
            let gpu: ID3D11Device = gpu.ok_or("D3D11 不可用")?;
            let dx: IDXGIDevice = gpu.cast().map_err(err)?;
            let dev: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dx)
                .map_err(err)?
                .cast()
                .map_err(err)?;
            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &dev,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                item.Size().map_err(err)?,
            )
            .map_err(err)?;
            let session = pool.CreateCaptureSession(&item).map_err(err)?;
            session.SetIsCursorCaptureEnabled(false).map_err(err)?;
            session.StartCapture().map_err(err)?;
            Ok(Self {
                hwnd,
                pid: pid(hwnd),
                geo,
                pool,
                session,
                engine,
            })
        }
    }
    pub fn guard(&self) -> Result<()> {
        if unsafe { GetForegroundWindow() } != self.hwnd
            || pid(self.hwnd) != self.pid
            || geometry(self.hwnd)? != self.geo
            || down(VK_F12)
        {
            return Err("游戏失焦、位置变化或急停".into());
        }
        Ok(())
    }
    pub fn read(&self, recognize: bool) -> Result<Frame> {
        self.guard()?;
        // Discard queued pre-action frames.
        for _ in 0..2 {
            if let Ok(f) = self.pool.TryGetNextFrame() {
                let _ = f.Close();
            } else {
                break;
            }
        }
        for _ in 0..80 {
            sleep(Duration::from_millis(25));
            self.guard()?;
            let Ok(f) = self.pool.TryGetNextFrame() else {
                continue;
            };
            let surface = f.Surface().map_err(err)?;
            let bmp = SoftwareBitmap::CreateCopyFromSurfaceAsync(&surface)
                .map_err(err)?
                .join()
                .map_err(err)?;
            f.Close().map_err(err)?;
            let (w, h) = (
                bmp.PixelWidth().map_err(err)?,
                bmp.PixelHeight().map_err(err)?,
            );
            let [x, y, cw, ch] = self.geo;
            let mut bounds = RECT::default();
            unsafe {
                DwmGetWindowAttribute(
                    self.hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&mut bounds as *mut RECT).cast(),
                    size_of::<RECT>() as u32,
                )
                .map_err(err)?;
            }
            let (ox, oy) = if (w, h) == (cw, ch) {
                (0, 0)
            } else {
                (x - bounds.left, y - bounds.top)
            };
            if ox < 0
                || oy < 0
                || ox + cw > w
                || oy + ch > h
                || cw < 1020
                || ch < 680
                || w > 8192
                || h > 8192
            {
                return Err("窗口捕获尺寸不匹配".into());
            }
            let buf = Buffer::Create((w * h * 4) as u32).map_err(err)?;
            bmp.CopyToBuffer(&buf).map_err(err)?;
            let mut bytes = vec![0; (w * h * 4) as usize];
            DataReader::FromBuffer(&buf)
                .map_err(err)?
                .ReadBytes(&mut bytes)
                .map_err(err)?;
            let mut client = Vec::new();
            for row in oy..oy + ch {
                let start = ((row * w + ox) * 4) as usize;
                client.extend_from_slice(&bytes[start..start + cw as usize * 4]);
            }
            let mut frame = Frame::normalized(&client, cw as usize, ch as usize, 4, true)?;
            if !recognize {
                return Ok(frame);
            }
            let ocr = self
                .engine
                .RecognizeAsync(&bmp)
                .map_err(err)?
                .join()
                .map_err(err)?;
            for line in ocr.Lines().map_err(err)? {
                for word in line.Words().map_err(err)? {
                    let rect = word.BoundingRect().map_err(err)?;
                    frame.words.push(Word {
                        x: ((rect.X + rect.Width / 2. - ox as f32) * W as f32 / cw as f32).round()
                            as i32,
                        y: ((rect.Y + rect.Height / 2. - oy as f32) * H as f32 / ch as f32).round()
                            as i32,
                        text: word.Text().map_err(err)?.to_string(),
                    });
                }
            }
            self.guard()?;
            return Ok(frame);
        }
        Err("窗口没有新帧".into())
    }
}

impl Game {
    // Coordinates are supplied only by the private state machine, never IPC.
    pub(super) fn input(
        &self,
        x: i32,
        y: i32,
        wheel: i32,
        allowed: impl Fn() -> bool,
    ) -> Result<()> {
        self.guard()?;
        let [left, top, w, h] = self.geo;
        let p = POINT {
            x: left + x * w / W as i32,
            y: top + y * h / H as i32,
        };
        unsafe {
            if !allowed()
                || WindowFromPoint(p) != self.hwnd
                || down(VK_LBUTTON)
                || down(VK_RBUTTON)
                || down(VK_F8)
            {
                return Err("操作中止，前台状态发生变化".into());
            }
            SetCursorPos(p.x, p.y).map_err(err)?;
            sleep(Duration::from_millis(45));
            let mut q = POINT::default();
            GetCursorPos(&mut q).map_err(err)?;
            self.guard()?;
            if !allowed()
                || q.x != p.x
                || q.y != p.y
                || WindowFromPoint(q) != self.hwnd
                || down(VK_F8)
            {
                return Err("鼠标已被接管".into());
            }
            let event = |flags| INPUT {
                r#type: INPUT_MOUSE,
                Anonymous: INPUT_0 {
                    mi: MOUSEINPUT {
                        dwFlags: flags,
                        mouseData: wheel as u32,
                        ..Default::default()
                    },
                },
            };
            let inputs = if wheel != 0 {
                vec![event(MOUSEEVENTF_WHEEL)]
            } else {
                vec![event(MOUSEEVENTF_LEFTDOWN), event(MOUSEEVENTF_LEFTUP)]
            };
            if SendInput(&inputs, size_of::<INPUT>() as i32) != inputs.len() as u32 {
                return Err("Windows 未接受完整输入".into());
            }
        }
        sleep(Duration::from_millis(400));
        Ok(())
    }
}

impl Game {
    // Numeric bounds only. Never type arbitrary strings, use clipboard data
    // or submit with Enter. The search state checks both the echo and result.
    pub(super) fn digits(&self, value: u16, allowed: impl Fn() -> bool) -> Result<()> {
        if !(1..=2545).contains(&value) {
            return Err("搜索数值越界".into());
        }
        self.guard()?;
        let [left, top, w, h] = self.geo;
        let point = POINT {
            x: left + w / 2,
            y: top + 974 * h / H as i32,
        };
        if !allowed()
            || unsafe { WindowFromPoint(point) } != self.hwnd
            || [
                VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_LBUTTON, VK_RBUTTON, VK_F8,
            ]
            .into_iter()
            .any(down)
        {
            return Err("数值输入已取消".into());
        }
        let mut inputs = vec![];
        for digit in value.to_string().bytes() {
            for flags in [KEYBD_EVENT_FLAGS::default(), KEYEVENTF_KEYUP] {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VIRTUAL_KEY(digit as u16),
                            dwFlags: flags,
                            ..Default::default()
                        },
                    },
                });
            }
        }
        self.guard()?;
        if !allowed()
            || unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) } != inputs.len() as u32
        {
            return Err("搜索数值输入中断".into());
        }
        sleep(Duration::from_millis(250));
        Ok(())
    }
}
