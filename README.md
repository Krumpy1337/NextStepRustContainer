# NextStep Desktop

A small Rust Windows app that opens **https://nextstep.krumpy.xyz/** in a native
WebView2 window. No Node, Python, Docker, or local web server is needed to run it.
The live website supplies the desktop and backend, so an internet connection is
required. Website updates appear without rebuilding this launcher.

## Build and run

Download the Windows x64 executable from
[GitHub Releases](https://github.com/Krumpy1337/NextStepRustContainer/releases).
The executable is unsigned; Windows may show a SmartScreen warning.

Requirements:

- Windows 10 or 11.
- Rust with the MSVC toolchain.
- Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK.
- [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/).

From PowerShell:

```powershell
Set-Location C:\Users\cjcot\Documents\NextStepRustContainer
cargo run
```

Build the standalone release executable:

```powershell
cargo build --release --locked
.\target\release\nextstep-desktop.exe
```

You can copy `target\release\nextstep-desktop.exe` elsewhere or create a Windows
shortcut to it. Other PCs still need the WebView2 Runtime; Rust and the build
tools are only needed on the build PC. No installer is included.

## Behavior and storage

- Native resizable window with normal Windows minimize/maximize/close controls.
- **F11** or **Alt+Enter** toggles borderless fullscreen on the current monitor.
  Press either shortcut again to restore the previous window size and position.
  Shortcuts work while web content, including text fields and embedded frames, is
  focused. Holding the keys does not repeatedly toggle fullscreen.
- Original retro cube icon embedded in the executable, title bar, and taskbar.
- Cookies, guest files, preferences, and browser storage persist under
  `%LOCALAPPDATA%\NextStepDesktop\WebView2`, independently of Edge or Chrome.
  Deleting this profile while the app is closed deletes local data, including
  guest files and TempleOS disks. Account data remains on the website.
- Ordinary page navigation stays inside the app, including same-window sign-in.
- Links requesting a new window open in your default browser. Popup-dependent
  integrations, notably Spotify's opener-based callback, are not supported inside
  this wrapper. Use the regular browser for those integrations. Discord and other
  providers may also restrict embedded-browser authentication.
- Downloads prompt for a save location.
- Network failures are displayed by WebView2; restore connectivity and use its
  context menu to reload. Startup and download failures show a native error dialog.
- No Rust IPC bridge, host shell, or unrestricted native filesystem API is exposed
  to the remote website. WebView2's standard browser file pickers remain available.

Spotify playback/DRM and Local Drive depend on WebView2's browser capabilities;
this wrapper does not add capabilities absent from the runtime.

## Icon

The multi-resolution Windows icon is checked in at `assets\nextstep.ico`.
It is an original design, not the official NeXT logo. Regenerate it on Windows:

```powershell
.\tools\generate-icon.ps1
```

Rebuild after changing the icon; it is embedded at compile time, so the executable
does not need a separate icon file when distributed.

## Check

```powershell
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```
