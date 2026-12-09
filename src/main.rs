#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{error::Error, io, path::PathBuf};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Icon, WindowBuilder},
};
use url::Url;
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

const SITE_URL: &str = "https://nextstep.krumpy.xyz/";

fn show_error(message: &str) {
    eprintln!("{message}");
    rfd::MessageDialog::new()
        .set_title("NextStep Desktop")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}

fn is_external_url_allowed(value: &str) -> bool {
    Url::parse(value).is_ok_and(|url| matches!(url.scheme(), "https" | "http" | "mailto" | "tel"))
}

fn open_external(value: &str) {
    if !is_external_url_allowed(value) {
        show_error("This link uses an unsupported address type and was not opened.");
        return;
    }
    if let Err(error) = open::that(value) {
        show_error(&format!(
            "Could not open the link in your default application: {error}"
        ));
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let local_data = std::env::var_os("LOCALAPPDATA")
        .filter(|path| !path.is_empty())
        .ok_or_else(|| io::Error::other("Windows LOCALAPPDATA is not set."))?;
    let profile = PathBuf::from(local_data)
        .join("NextStepDesktop")
        .join("WebView2");
    std::fs::create_dir_all(&profile)?;

    let event_loop = EventLoop::new();
    let icon = Icon::from_resource(1, None)?;
    let window = WindowBuilder::new()
        .with_title("NextStep Desktop")
        .with_window_icon(Some(icon.clone()))
        .with_taskbar_icon(Some(icon))
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(800.0, 600.0))
        .build(&event_loop)?;
    let mut context = WebContext::new(Some(profile));
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(SITE_URL)
        .with_devtools(cfg!(debug_assertions))
        .with_navigation_handler(|value| {
            if Url::parse(&value).is_ok_and(|url| matches!(url.scheme(), "https" | "http")) {
                true
            } else {
                open_external(&value);
                false
            }
        })
        .with_new_window_req_handler(|value, _features| {
            open_external(&value);
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|_url, destination| {
            let mut dialog = rfd::FileDialog::new().set_title("Save NextStep download");
            if let Some(name) = destination.file_name() {
                dialog = dialog.set_file_name(name.to_string_lossy());
            }
            match dialog.save_file() {
                Some(path) => {
                    *destination = path;
                    true
                }
                None => false,
            }
        })
        .with_download_completed_handler(|_url, _path, success| {
            if !success {
                show_error("The download did not complete. Please retry from NextStep.");
            }
        })
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        // The browser and its profile must outlive the native event loop.
        let _keep_alive = (&window, &webview, &context);
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}

fn main() {
    if let Err(error) = run() {
        show_error(&format!(
            "Could not start NextStep Desktop: {error}\n\n\
             Ensure the Microsoft Edge WebView2 Evergreen Runtime is installed."
        ));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::is_external_url_allowed;
    use tao::{dpi::PhysicalSize, platform::windows::IconExtWindows, window::Icon};

    #[test]
    fn loads_embedded_windows_icon_at_small_and_large_sizes() {
        for size in [16, 32, 256] {
            Icon::from_resource(1, Some(PhysicalSize::new(size, size)))
                .expect("The executable must contain the app icon");
        }
    }

    #[test]
    fn accepts_web_and_contact_links() {
        for value in [
            "https://portfolio.krumpy.xyz/",
            "http://example.com/",
            "mailto:hello@example.com",
            "tel:+6421000000",
        ] {
            assert!(is_external_url_allowed(value), "{value}");
        }
    }

    #[test]
    fn rejects_local_files_scripts_and_arbitrary_protocols() {
        for value in [
            "file:///C:/Windows/notepad.exe",
            "javascript:alert(1)",
            "data:text/html,hello",
            "custom-app:launch",
            "not a URL",
        ] {
            assert!(!is_external_url_allowed(value), "{value}");
        }
    }
}
