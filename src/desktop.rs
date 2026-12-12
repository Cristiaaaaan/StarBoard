//! Native window hosting the dashboard in the system web view
//! (WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux).

use std::io::Cursor;
use std::path::Path;

use anyhow::{Context, Result};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::{Icon, Theme, WindowBuilder};
use wry::{WebContext, WebViewBuilder};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
/// Matches `--bg` of the dark theme, so the window never flashes white.
const BACKGROUND: (u8, u8, u8, u8) = (5, 7, 13, 255);

fn icon() -> Result<Icon> {
    let mut decoder = png::Decoder::new(Cursor::new(ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info()?;
    let mut rgba = vec![0; reader.output_buffer_size().context("icon too large")?];
    let frame = reader.next_frame(&mut rgba)?;
    rgba.truncate(frame.buffer_size());
    Ok(Icon::from_rgba(rgba, frame.width, frame.height)?)
}

/// Opens the window on `url` and runs the event loop until it is closed.
pub fn run(url: &str, data_dir: &Path) -> Result<()> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("StarBoard")
        .with_inner_size(LogicalSize::new(1440.0, 900.0))
        .with_min_inner_size(LogicalSize::new(820.0, 560.0))
        .with_window_icon(Some(icon()?))
        .with_theme(Some(Theme::Dark))
        .build(&event_loop)?;

    // Keeps the web view's cache and local storage (theme, language) with
    // the rest of StarBoard's data instead of next to the executable.
    let mut context = WebContext::new(Some(data_dir.join("webview")));
    let builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(url)
        .with_background_color(BACKGROUND)
        .with_devtools(cfg!(debug_assertions));
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(window.default_vbox().context("no GTK container")?)?
    };

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        // Owned here so they live as long as the loop.
        let _ = (&window, &webview, &context);
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *control_flow = ControlFlow::Exit;
        }
    })
}

/// Reports a startup failure; without a console a message box is the only
/// thing the user would see.
pub fn fatal(message: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let (text, title) = (wide(message), wide("StarBoard"));
        // SAFETY: both buffers are NUL-terminated UTF-16 and outlive the call.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
    }
    #[cfg(not(windows))]
    eprintln!("StarBoard: {message}");
}
