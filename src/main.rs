#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{error::Error, io, path::PathBuf};
use tao::{
    dpi::LogicalSize,
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    keyboard::{KeyCode, ModifiersState},
    platform::windows::{IconExtWindows, WindowBuilderExtWindows},
    window::{Fullscreen, Icon, WindowBuilder},
};
use url::Url;
use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS,
        ICoreWebView2AcceleratorKeyPressedEventArgs,
    },
};
use windows::Win32::{
    Foundation::{E_FAIL, E_POINTER},
    UI::Input::KeyboardAndMouse::{
        GetKeyState, VK_CONTROL, VK_F11, VK_LWIN, VK_MENU, VK_RETURN, VK_RWIN, VK_SHIFT,
    },
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewExtWindows};

const SITE_URL: &str = "https://nextstep.krumpy.xyz/";

enum AppEvent {
    ToggleFullscreen,
    ShortcutError(String),
}

fn keyboard_modifiers() -> ModifiersState {
    let mut modifiers = ModifiersState::empty();
    // GetKeyState reads the key state associated with the current UI-thread message.
    unsafe {
        modifiers.set(ModifiersState::ALT, GetKeyState(i32::from(VK_MENU.0)) < 0);
        modifiers.set(
            ModifiersState::CONTROL,
            GetKeyState(i32::from(VK_CONTROL.0)) < 0,
        );
        modifiers.set(
            ModifiersState::SHIFT,
            GetKeyState(i32::from(VK_SHIFT.0)) < 0,
        );
        modifiers.set(
            ModifiersState::SUPER,
            GetKeyState(i32::from(VK_LWIN.0)) < 0 || GetKeyState(i32::from(VK_RWIN.0)) < 0,
        );
    }
    modifiers
}

fn is_fullscreen_shortcut(key: u32, modifiers: ModifiersState) -> bool {
    (key == u32::from(VK_F11.0) && modifiers.is_empty())
        || (key == u32::from(VK_RETURN.0) && modifiers == ModifiersState::ALT)
}

fn is_initial_key_press(kind: COREWEBVIEW2_KEY_EVENT_KIND, repeat: bool) -> bool {
    !repeat
        && matches!(
            kind,
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN | COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
        )
}

fn handle_fullscreen_accelerator(
    args: &ICoreWebView2AcceleratorKeyPressedEventArgs,
) -> windows::core::Result<bool> {
    let mut key = 0;
    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
    let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
    // WebView2 supplies live COM event arguments only for the duration of this callback.
    unsafe {
        args.VirtualKey(&mut key)?;
        args.KeyEventKind(&mut kind)?;
        args.PhysicalKeyStatus(&mut status)?;
        let mut modifiers = keyboard_modifiers();
        modifiers.set(ModifiersState::ALT, status.IsMenuKeyDown.as_bool());
        if !is_fullscreen_shortcut(key, modifiers) {
            return Ok(false);
        }
        args.SetHandled(true)?;
    }
    Ok(is_initial_key_press(kind, status.WasKeyDown.as_bool()))
}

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

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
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

    let proxy = event_loop.create_proxy();
    let accelerator_handler =
        AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let result = args
                .ok_or_else(|| windows::core::Error::from_hresult(E_POINTER))
                .and_then(|args| handle_fullscreen_accelerator(&args))
                .and_then(|toggle| {
                    if toggle {
                        proxy
                            .send_event(AppEvent::ToggleFullscreen)
                            .map_err(|error| {
                                windows::core::Error::new(E_FAIL, error.to_string())
                            })?;
                    }
                    Ok(())
                });
            if let Err(error) = &result {
                let message = format!("Fullscreen shortcut failed: {error}");
                eprintln!("{message}");
                if let Err(error) = proxy.send_event(AppEvent::ShortcutError(message)) {
                    eprintln!("Could not report fullscreen shortcut failure: {error}");
                }
            }
            result
        }));
    let mut accelerator_token = 0;
    // Register on the native controller so shortcuts also work in focused frames and text fields.
    unsafe {
        webview
            .controller()
            .add_AcceleratorKeyPressed(&accelerator_handler, &mut accelerator_token)?;
    }

    event_loop.run(move |event, _, control_flow| {
        // The browser and its profile must outlive the native event loop.
        let _keep_alive = (&window, &webview, &context);
        *control_flow = ControlFlow::Wait;
        let toggle = match event {
            Event::UserEvent(AppEvent::ToggleFullscreen) => true,
            Event::UserEvent(AppEvent::ShortcutError(message)) => {
                show_error(&message);
                false
            }
            Event::WindowEvent {
                event:
                    WindowEvent::KeyboardInput {
                        event,
                        is_synthetic: false,
                        ..
                    },
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                let key = match event.physical_key {
                    KeyCode::F11 => u32::from(VK_F11.0),
                    KeyCode::Enter | KeyCode::NumpadEnter => u32::from(VK_RETURN.0),
                    _ => 0,
                };
                is_fullscreen_shortcut(key, keyboard_modifiers())
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
                false
            }
            _ => false,
        };
        if toggle {
            let fullscreen = if window.fullscreen().is_some() {
                None
            } else {
                Some(Fullscreen::Borderless(window.current_monitor()))
            };
            window.set_fullscreen(fullscreen);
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
    use super::{is_external_url_allowed, is_fullscreen_shortcut, is_initial_key_press};
    use tao::keyboard::ModifiersState;
    use tao::{dpi::PhysicalSize, platform::windows::IconExtWindows, window::Icon};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP,
        COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F11, VK_RETURN};

    #[test]
    fn recognizes_both_fullscreen_shortcuts() {
        assert!(is_fullscreen_shortcut(
            u32::from(VK_F11.0),
            ModifiersState::empty()
        ));
        assert!(is_fullscreen_shortcut(
            u32::from(VK_RETURN.0),
            ModifiersState::ALT
        ));
    }

    #[test]
    fn leaves_other_keys_and_modifier_combinations_alone() {
        assert!(!is_fullscreen_shortcut(
            u32::from(VK_RETURN.0),
            ModifiersState::empty()
        ));
        assert!(!is_fullscreen_shortcut(65, ModifiersState::ALT));
        for extra in [
            ModifiersState::CONTROL,
            ModifiersState::SHIFT,
            ModifiersState::SUPER,
        ] {
            assert!(!is_fullscreen_shortcut(u32::from(VK_F11.0), extra));
            assert!(!is_fullscreen_shortcut(
                u32::from(VK_RETURN.0),
                ModifiersState::ALT | extra
            ));
        }
        assert!(!is_fullscreen_shortcut(
            u32::from(VK_F11.0),
            ModifiersState::ALT
        ));
    }

    #[test]
    fn toggles_only_on_initial_key_down_not_repeats_or_releases() {
        for kind in [
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
            COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        ] {
            assert!(is_initial_key_press(kind, false));
            assert!(!is_initial_key_press(kind, true));
        }
        for kind in [
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP,
            COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_UP,
        ] {
            assert!(!is_initial_key_press(kind, false));
        }
    }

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
