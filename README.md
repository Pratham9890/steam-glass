# Steam Glass

The Steam client on Windows as one sheet of liquid glass. Your live desktop bends and blurs behind it, and behind every menu.

## Install

1. Install [Millennium](https://steambrew.app) and start Steam once.
2. Download `steam-glass-windows-x64.zip` from [Releases](https://github.com/Pratham9890/steam-glass/releases) and extract it.
3. Run `Install.cmd`. Steam restarts if the theme was not chosen before.

From then on the glass waits for Steam when Windows starts. To remove it, run `Uninstall.cmd`.

Needs Windows 10 version 2004 or newer.

## How it works

- **Engine** (`engine/`, Rust): copies the desktop on the graphics card and draws it, bent like thick glass, in a window right below Steam's. It only draws when something behind Steam changes, and rests while Steam is covered or closed.
- **Theme** (`theme/`, for [Millennium](https://github.com/SteamClientHomebrew/Millennium)): makes Steam's own pages clear and tells the engine where menus are. It can only be reached from this PC.

The library, friends list, chats, menus, dialogs and the store are glass. Community and profile pages stay as Steam makes them. The button with the two sliders at the top right of Steam opens the glass settings: bend, blur, darkness, edge light, start with Steam, and showing Steam in screenshots.

Steam is left out of screenshots and recordings while the glass runs, as the glass would otherwise see itself.

## Build

GitHub Actions builds every push. On your own PC, with Rust:

    cd engine
    cargo build --release --workspace

Put `steam-glass.exe` and `steam_glass_hook.dll` in `dist/`, then run `Install.cmd`.

Not affiliated with or endorsed by Valve. The lens is adapted from rust-glass (MIT or Apache-2.0).
