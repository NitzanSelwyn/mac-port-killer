# Mac Port Killer 🔌

A lightweight macOS system tray application for monitoring and managing network ports with ease. Built with Tauri 2.0 for optimal performance and minimal resource usage.

![macOS](https://img.shields.io/badge/macOS-12%2B-blue)
![Rust](https://img.shields.io/badge/rust-1.70%2B-orange)
![Tauri](https://img.shields.io/badge/tauri-2.0-yellow)
![License](https://img.shields.io/badge/license-MIT-green)

## Features

- **Real-time Port Monitoring**: View all active TCP/UDP ports and their associated processes
- **Process Management**: Safely terminate processes using specific ports with confirmation dialogs
- **System Tray Integration**: Always accessible from your menu bar
- **Minimal Resource Usage**: < 50MB RAM, < 5% CPU during idle
- **Protected Processes**: Built-in safeguards for critical system processes
- **Search & Filter**: Quickly find specific ports or processes

## Requirements

- macOS 12.0 (Monterey) or later
- Xcode Command Line Tools

## Installation

### Option 1: Download Pre-built Release

1. Download the latest `.dmg` file from the [Releases](https://github.com/nitzanslwyn/mac-port-killer/releases) page
2. Open the DMG and drag Mac Port Killer to your Applications folder
3. Right-click the app and select "Open" to bypass Gatekeeper on first launch

### Option 2: Build from Source

```bash
# Prerequisites
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo install tauri-cli

# Clone and build
git clone https://github.com/yourusername/mac-port-killer.git
cd mac-port-killer
cargo tauri build
```

## Usage

1. Launch Mac Port Killer - it will appear in your menu bar
2. Click the icon to view active ports
3. Search or scroll to find the port you want to manage
4. Click "Kill" next to a port to terminate its process
5. Confirm the action in the dialog that appears

### Keyboard Shortcuts

- `Cmd+R` - Refresh port list
- `Cmd+Q` - Quit application
- `Cmd+F` - Focus search field (when window is open)

## Security & Permissions

Mac Port Killer requires the following permissions:
- **Network Access**: To read network socket information
- **Process Access**: To read process information and send termination signals

The app uses ad-hoc code signing for distribution. You may see an "unidentified developer" warning on first launch - this is normal for non-notarized apps.

## Development

### Project Structure

```
mac-port-killer/
├── src-tauri/          # Rust backend
│   ├── src/
│   │   ├── main.rs
│   │   ├── port_monitor.rs
│   │   ├── process_manager.rs
│   │   └── commands.rs
│   └── Cargo.toml
├── src/                # Frontend
│   ├── index.html
│   ├── styles.css
│   └── main.js
└── icons/              # App icons
```

### Building

```bash
# Development
cargo tauri dev

# Production build
cargo tauri build

# Run tests
cargo test
```

## Contributing

Contributions are welcome! Please feel free to submit a Pull Request. For major changes, please open an issue first to discuss what you would like to change.

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- Built with [Tauri](https://tauri.app/) - A framework for building tiny, blazing fast binaries
- Uses [netstat2](https://crates.io/crates/netstat2) for network monitoring
- Icons by [Your Icon Source]

## Support

If you encounter any issues or have questions:
- Open an [Issue](https://github.com/yourusername/mac-port-killer/issues)
- Check the [Wiki](https://github.com/yourusername/mac-port-killer/wiki) for troubleshooting

---

Made with ❤️ for the macOS developer community