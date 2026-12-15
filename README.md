<img src=".github/readme/banner.svg" width="100%" alt="StarBoard: real-time dashboard for a Starlink dish and router. Rust, tokio, axum, tonic, wry. v2.0.0, MIT.">

A single Rust executable: double-click it and the dashboard opens in its own window, with live charts. It can also run headless as a web server for phones and other PCs.

Every number on the page comes from the dish (`192.168.100.1:9200`), the Starlink router (`192.168.1.1:9000`) or a speed test against `speed.cloudflare.com`. Nothing is simulated or estimated: when a device can't be reached, its panels show it as unreachable.

<img src=".github/readme/features.svg" width="100%" alt="Features: live data every second, last 15 minutes, sky map, event log, 7-day history, speed test, router and system details.">

<details>
<summary><b>Everything it shows</b></summary>

- **Live (1 s):** PoP latency, dropped pings, downlink/uplink traffic, signal quality, uptime, active alerts and outages.
- **Last 15 minutes:** traffic, latency with dropped pings, latency distribution (median/P90/P99), dish power draw. Data comes from the dish's own 1 Hz history.
- **Sky map:** the dish's obstruction map (north up), current and ideal pointing, time obstructed, map completeness.
- **Alignment:** azimuth, elevation, tilt, offset from the ideal pointing reported by the dish.
- **Event log:** the dish event log since boot (outages, packet loss, Ethernet alerts…) on a timeline.
- **Long-term history:** StarBoard folds the 1 Hz samples into one point per minute and keeps 7 days in `metrics.jsonl`.
- **Speed test:** on demand or on a schedule (Cloudflare endpoints); results kept in `speedtests.jsonl`.
- **Router:** public and CGNAT IP, IPv6, router pings (internet, PoP, dish), PoE power, temperature and thermal throttling of each Wi-Fi radio, connected devices with band, signal, link rate and traffic.
- **System:** hardware/firmware, service class, account state, bandwidth limits, GPS, Ethernet speed, subsystems, snow melt, power save, boot sequence timings.

UI in Italian or English, dark or light theme.

</details>

## Run

```bash
cargo build --release
```

- **App:** run `target/release/starboard(.exe)`. The window uses the system web view (WebView2 on Windows, preinstalled on Windows 10/11; WKWebView on macOS; WebKitGTK on Linux). Closing the window quits the app.
- **Web server:** `starboard --server`, then open `http://<pc-address>:5000` from any device on the network.

Data (history, speed tests, window settings, and `starboard.log` for the app on Windows) lives in the per-user data folder: `%APPDATA%\StarBoard` on Windows, `~/Library/Application Support/StarBoard` on macOS, `~/.local/share/StarBoard` on Linux.

| Variable | Default | |
|---|---|---|
| `STARBOARD_DISH` | `192.168.100.1:9200` | dish gRPC address |
| `STARBOARD_ROUTER` | `192.168.1.1:9000` | router gRPC address, `off` to disable |
| `STARBOARD_BIND` | `0.0.0.0:5000` | listen address for `--server` (the app uses a private loopback port) |
| `STARBOARD_DATA` | per-user data folder | folder for history, speed tests and logs |
| `STARBOARD_SPEEDTEST_EVERY_MIN` | `0` | automatic speed test interval (0 = off, max 1440); also settable from the UI |
| `RUST_LOG` | `info` | log level |

Requirements: be on the Starlink network (or route `192.168.100.1` to it), dish powered on. A third-party router in bypass mode still reaches the dish if it routes `192.168.100.0/24`.

### Building on Windows

With the MSVC toolchain, install the Visual Studio C++ build tools. With the GNU toolchain (`stable-x86_64-pc-windows-gnu`), a MinGW-w64 toolchain with `dlltool` and `as` on `PATH` is needed (e.g. `winget install BrechtSanders.WinLibs.POSIX.UCRT`).

MSVC builds link the WebView2 loader statically. GNU builds load `WebView2Loader.dll` at startup, so ship it next to the executable: it is in `target/release/build/webview2-com-sys-*/out/x64/`.

## API

| Endpoint | |
|---|---|
| `GET /api/stream` | server-sent events, one `tick` per second with the full snapshot |
| `GET /api/snapshot` | the same snapshot once |
| `GET /api/history` | dish 15-minute history and event log |
| `GET /api/obstruction-map` | obstruction map grid |
| `GET /api/metrics?hours=24` | per-minute history (1–168 h) |
| `GET /api/speedtest` | speed test results |
| `POST /api/speedtest` | start a test (409 if one is running) |
| `POST /api/speedtest/schedule` | `{"every_min": 60}` |

## Layout

```
src/
  main.rs       config, startup (window or --server)
  desktop.rs    native window with the system web view
  proto.rs      protobuf messages (field numbers from the dish's gRPC reflection)
  grpc.rs       SpaceX.API.Device.Device/Handle client
  labels.rs     enum names
  dish.rs       dish polling and JSON views
  router.rs     router polling
  metrics.rs    per-minute recorder
  speedtest.rs  Cloudflare speed test
  state.rs      shared state, snapshot
  web.rs        HTTP API, SSE, embedded assets
web/            index.html, style.css, js/ (ES modules), vendor/echarts.min.js
assets/         app icon (icon.ico embedded by build.rs, icon.png for the window)
```

## License

MIT; see [LICENSE](LICENSE). ECharts is Apache-2.0.
