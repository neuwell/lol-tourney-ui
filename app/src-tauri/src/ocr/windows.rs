//! Windows: the banner area of the game window, copied from the screen, and
//! Windows' built-in OCR (Windows.Media.Ocr).
//!
//! Copying just the banner area (a few hundred by ~100 px) a few times a
//! second with GDI is cheap. It reads what is on screen, so the game should
//! run borderless or windowed (exclusive fullscreen may read black) and be
//! visible.

use windows::core::{w, HSTRING};
use windows::Globalization::Language as WinLanguage;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::{OcrEngine, OcrResult};
use windows::Security::Cryptography::CryptographicBuffer;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    GetDC, GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, SRCCOPY,
};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect, IsIconic};

use super::{Frame, FrameSource, Language, Region, TextRecognizer, Word};

/// The game (and spectator) client's window.
pub struct GameWindow;

impl GameWindow {
    pub fn new() -> Self {
        Self
    }

    fn find() -> Option<HWND> {
        let hwnd = unsafe { FindWindowW(None, w!("League of Legends (TM) Client")) }.ok()?;
        (!unsafe { IsIconic(hwnd) }.as_bool()).then_some(hwnd)
    }
}

/// Whether the game window is open, minimized or closed.
pub enum GameWindowState {
    Closed,
    Minimized,
    /// Its handle and client area on screen (x, y, width, height).
    Open {
        hwnd: isize,
        rect: (i32, i32, i32, i32),
    },
}

/// The game window, for the replay recorder.
pub fn game_window_state() -> GameWindowState {
    let Ok(hwnd) = (unsafe { FindWindowW(None, w!("League of Legends (TM) Client")) }) else {
        return GameWindowState::Closed;
    };
    if unsafe { IsIconic(hwnd) }.as_bool() {
        return GameWindowState::Minimized;
    }
    match client_rect() {
        Some(rect) => GameWindowState::Open {
            hwnd: hwnd.0 as isize,
            rect,
        },
        None => GameWindowState::Closed,
    }
}

/// The game window's client area on screen (x, y, width, height in
/// pixels), for the replay recorder; `None` when it isn't open.
pub fn client_rect() -> Option<(i32, i32, i32, i32)> {
    let hwnd = GameWindow::find()?;
    let mut client = RECT::default();
    unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
    let (w, h) = (client.right - client.left, client.bottom - client.top);
    if w < 1 || h < 1 {
        return None;
    }
    let mut origin = POINT::default();
    unsafe { ClientToScreen(hwnd, &mut origin) }.ok().ok()?;
    Some((origin.x, origin.y, w, h))
}

/// The game's process id (its window's), for recording only its sound.
pub fn process_id() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let hwnd = GameWindow::find()?;
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    (pid != 0).then_some(pid)
}

/// The DXGI output (monitor) of the first GPU that wholly contains the
/// screen rectangle `(x, y, width, height)`: its index and the rectangle's
/// offset in it, as ffmpeg's ddagrab takes them.
pub fn dxgi_output_for(rect: (i32, i32, i32, i32)) -> Option<(u32, i32, i32)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    let (x, y, w, h) = rect;
    let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
    let adapter = unsafe { factory.EnumAdapters1(0) }.ok()?;
    for i in 0.. {
        let output = unsafe { adapter.EnumOutputs(i) }.ok()?;
        let Ok(desc) = (unsafe { output.GetDesc() }) else {
            continue;
        };
        let d = desc.DesktopCoordinates;
        if x >= d.left && y >= d.top && x + w <= d.right && y + h <= d.bottom {
            return Some((i, x - d.left, y - d.top));
        }
    }
    None
}

impl FrameSource for GameWindow {
    fn grab(&mut self, region: Region) -> Result<Option<Frame>, String> {
        let Some(hwnd) = Self::find() else {
            return Ok(None);
        };
        let mut client = RECT::default();
        unsafe { GetClientRect(hwnd, &mut client) }.map_err(|e| e.to_string())?;
        let (cw, ch) = (
            (client.right - client.left) as f64,
            (client.bottom - client.top) as f64,
        );
        if cw < 1.0 || ch < 1.0 {
            return Ok(None);
        }
        let mut origin = POINT::default();
        unsafe { ClientToScreen(hwnd, &mut origin) }
            .ok()
            .map_err(|e| e.to_string())?;
        let x = origin.x + (cw * region.left) as i32;
        let y = origin.y + (ch * region.top) as i32;
        let width = (cw * (region.right - region.left)) as i32;
        let height = (ch * (region.bottom - region.top)) as i32;
        copy_screen(x, y, width, height).map(Some)
    }
}

/// Copies a rectangle of the screen as top-down BGRA.
fn copy_screen(x: i32, y: i32, width: i32, height: i32) -> Result<Frame, String> {
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let previous = SelectObject(memory, bitmap);
        let copied = BitBlt(memory, 0, 0, width, height, screen, x, y, SRCCOPY);

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bgra = vec![0u8; (width * height * 4) as usize];
        let lines = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(bgra.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );

        SelectObject(memory, previous);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);

        copied.map_err(|e| format!("screen copy failed: {e}"))?;
        if lines == 0 {
            return Err("screen copy returned no pixels".to_string());
        }
        Ok(Frame {
            width: width as usize,
            height: height as usize,
            bgra,
        })
    }
}

/// Windows.Media.Ocr, one engine per language (the language pack must be installed).
pub struct WindowsOcr {
    engine: Option<(Language, OcrEngine)>,
}

impl WindowsOcr {
    pub fn new() -> Self {
        // WinRT needs the thread initialised; already-initialised is fine.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        Self { engine: None }
    }

    fn engine(&mut self, language: Language) -> Result<&OcrEngine, String> {
        if self.engine.as_ref().map(|(l, _)| *l) != Some(language) {
            let tag = match language {
                Language::English => "en-US",
                Language::Japanese => "ja-JP",
            };
            let lang =
                WinLanguage::CreateLanguage(&HSTRING::from(tag)).map_err(|e| e.to_string())?;
            let engine = OcrEngine::TryCreateFromLanguage(&lang).map_err(|_| {
                format!(
                    "Windows OCR for {tag} isn't installed (Settings > Time & language > Language)"
                )
            })?;
            self.engine = Some((language, engine));
        }
        Ok(&self.engine.as_ref().expect("just set").1)
    }
}

impl WindowsOcr {
    fn run(&mut self, frame: &Frame, language: Language) -> Result<OcrResult, String> {
        let buffer =
            CryptographicBuffer::CreateFromByteArray(&frame.bgra).map_err(|e| e.to_string())?;
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            frame.width as i32,
            frame.height as i32,
        )
        .map_err(|e| e.to_string())?;
        self.engine(language)?
            .RecognizeAsync(&bitmap)
            .and_then(|op| op.get())
            .map_err(|e| e.to_string())
    }
}

impl TextRecognizer for WindowsOcr {
    fn recognize(&mut self, frame: &Frame, language: Language) -> Result<String, String> {
        let result = self.run(frame, language)?;
        Ok(result.Text().map_err(|e| e.to_string())?.to_string())
    }

    fn recognize_words(&mut self, frame: &Frame, language: Language) -> Result<Vec<Word>, String> {
        let result = self.run(frame, language)?;
        let mut words = Vec::new();
        for line in result.Lines().map_err(|e| e.to_string())? {
            for word in line.Words().map_err(|e| e.to_string())? {
                let rect = word.BoundingRect().map_err(|e| e.to_string())?;
                words.push(Word {
                    text: word.Text().map_err(|e| e.to_string())?.to_string(),
                    left: f64::from(rect.X),
                    top: f64::from(rect.Y),
                    right: f64::from(rect.X + rect.Width),
                    bottom: f64::from(rect.Y + rect.Height),
                });
            }
        }
        Ok(words)
    }
}
