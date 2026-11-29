# QuotaHub 0.42.0 — consolidated development preview

A local read-only Codex quota monitor written in Rust, with a native Windows notification-area preview. Not an official OpenAI product. No external backend or prompt generation.

## Run on Windows

Requires the existing Rust/MSVC environment used for BatteryHub and a signed-in Codex Desktop or CLI (ChatGPT account). In PowerShell in the extracted directory:

```powershell
& .\Start-QuotaHub.ps1
```

If PowerShell blocks a downloaded script, inspect it and use `Unblock-File -LiteralPath .\Start-QuotaHub.ps1` for that file only. Automatic discovery checks the stable Codex Desktop bin directory, PATH, current and legacy npm layouts, and accessible Microsoft Store package directories. If no executable is detected or the selected executable fails, supply the known working full path:

```powershell
& .\Start-QuotaHub.ps1 -CodexExe 'C:\path\to\codex.exe'
```

Use `-ProbeOnly` to run tests/build and print the quota without launching the tray. Cargo may fetch public crates at build time. No account emails, credentials, cookies or raw RPC responses are printed by QuotaHub. Output contains quota numbers, plan and reset timestamps. Unix timestamps are seconds; tooltips show local time with UTC offset.

### Preview behavior

Two native notification-area icons, 5-hour and weekly, each with a number and a small bar. Hover for the label and reset timestamp; left click opens a temporary native details dialog, right click opens refresh/exit. If Windows hides them, use its notification-area settings. This is **not** the final XAML taskbar strip. No Explorer injection, no overlay, no admin, no autostart, no modification of BatteryHub. Missing data shows `-`; old data becomes unavailable after three minutes, with failure backoff. No credit-reset action exists. The tray launches a short-lived Codex process on each poll (one minute after success); its resource usage has not been benchmarked. Exiting allows an active read to finish before process shutdown.

## Architecture

- `src/model.rs`: normalized five-hour/weekly snapshots, by duration not primary/secondary order.
- `src/rpc.rs`: App Server NDJSON transport, account-type check and read-only request allowlist. Uses the existing Codex authentication; no raw token reads. No `turn/start`, no reset consumption. A subprocess can perform normal managed authentication operations internally.
- `src/win_icons.rs`: extracted and adapted BatteryHub native icon renderer.
- `src/win_tray.rs`: independent native notification-area preview, polling and fallback error handling.
- `src/bin/quotahub-probe.rs`: sanitized one-shot diagnostics.
- `tests/quotas.rs`: five parser unit tests covering mixed bucket ordering, absent windows, invalid values, duplicate windows and bounds.

Protocol reference: https://developers.openai.com/codex/app-server/ (account/read, account/rateLimits/read, initialize/initialized). Uses `rateLimitsByLimitId.codex` or the compatible single-bucket view. Only 300/10080 minute windows are displayed.

## License and credit

GPL-3.0-or-later. `src/win_icons.rs` is derived from BatteryHub by ferloom (https://github.com/ferloom/Wireless-Device-Battery-Monitor), based on the work of krisgfx9 and contributors, from the user-supplied archive. Retain this attribution and LICENSE in redistributions. The experimental XAML bridge is also derived from BatteryHub; see the 0.2.0 notes below. Other source is newly developed for QuotaHub. No original BatteryHub installer or updater is included.

## 0.2.0 — opt-in XAML preview

The 0.1.1 Rust tests (7/7), release build and real automatic quota probe passed on the project owner's Windows PC. The 0.2.0 revision passed the seven Rust tests, Windows MSVC release build, native protocol and hook tests, and displayed the XAML surface alongside BatteryHub on the owner’s Windows build. The portable C++ bridge protocol test passed with GCC in the development container. The previous tray mode remains available (`Start-QuotaHub.ps1`).

The native bridge and C++ host are adapted from the user-supplied BatteryHub Personal-XAML commit `23cbd9470dce3c80b31b27efb7dbcef85ee5e11a`, by ferloom and contributors. The inherited exact Windows 11 build 26300.9818 (26H2), taskbar.dll hash, PDB hash, GUID and age checks are unchanged. The package includes **no PDB**, no binary and no installer. The launch script reuses a matching local PDB from the existing development checkout; it copies the PDB only into the local build output. Do not distribute that symbol file. The native host uses thread-specific Explorer hooks, just as the supplied BatteryHub source did; no Explorer restart or disk patch is requested.

After closing only the previous QuotaHub tray preview, run `Start-QuotaHub-Xaml.ps1`. Use `-BuildOnly` to build without attaching. Use `-PdbPath` to specify a matching local PDB if the default BatteryHub paths do not contain it. Stop with `Stop-QuotaHub-Xaml.ps1`. BatteryHub is never stopped, rebuilt, installed or modified by these scripts. Keep its existing working installation intact.

The app publishes a compact, DPI-scaled, premultiplied BGRA surface with two real percentages (`5h` and `7d`). It hides the two ordinary tray icons only while the inherited verified slot/heartbeat check succeeds. Click opens the new native graphical dashboard; right click opens the native refresh/exit menu. Stale data shows dashes. The native path has isolated mappings, registered messages, timer IDs, executable/DLL identities, stop event, service mutex and logs. XAML element names retain a `BatteryHubQuotaHub` prefix intentionally, so the old BatteryHub host excludes them from its drag anchor list.

**Important coexistence limitation:** the original Grid implementation snapshots native column indices and restores them at detach. Two independent Grid hosts cannot safely coordinate those snapshots, even with separate IPC names. This preview therefore rejects a Grid tray before inserting any element, and stops retrying that explicitly unsupported layout. Only a verified horizontal StackPanel tray is eligible for simultaneous XAML integration. A shared Grid layout coordinator (with a single owner of column modifications) is required for the Grid case; not implemented here. The default position is after NotifyIconStack and locked for this test. Native attachment and visible coexistence were observed on the owner’s build in 0.2.0. Drag positioning, long-running stability and resource usage remain unverified.

## 0.3.0 — presentation and usage dashboard

- 112 DIP taskbar strip (previously 132), regular Segoe UI Variable Text, measured labels/values and restrained severity colors on values only. Existing native C++ adapter unchanged.
- Non-modal native dashboard with exact local reset times, countdown, quota bars, refresh button/F5, plan and reset credits (unavailable when not returned), theme and DPI awareness.
- Session-only history (1/6/24 hour views), bounded to 24 hours / 2,048 actual readings; gaps and reset boundaries are not interpolated. No persistent account identifiers or history files.
- Two history logic tests; 9 Rust tests total expected. The new Rust/Win32 code requires compilation and visual QA on Windows. No claim of new build success is made.
- Stop script waits for the QuotaHub worker before an update. For rollback, safely stop QuotaHub then extract the 0.2.0 archive and start it as before. No BatteryHub files are modified.

## 0.4.0 — BatteryHub UI port

- `src/gui.rs` is copied byte-for-byte from BatteryHub Personal-XAML commit `23cbd94` (ferloom and contributors, GPL-3.0-or-later); `ui.rs` and `util.rs` supply the small required compatibility surface. QuotaHub's dashboard and hover card use the original Theme, Fonts, Buffer, card, ring, gradient and button primitives. Dashboard layout and quota-specific content are adapted, not the entire device-specific dashboard or original hover animation engine.
- A centered standalone dashboard with two quota selectors, Overview, History and Statistics tabs, rounded metric cards, local reset timestamps, session chart, account information and refresh. Statistics are observed only: minimum, maximum, samples and drop in percentage points over valid consecutive readings. No future usage estimate.
- Existing XAML pointer Enter/Move events trigger a per-quota hover card after a short delay. Pointer can move into the card without activating it; leaving both closes the card. Native tray fallback keeps standard tooltips. No changes to the C++ XAML host or protocol.
- Narrower taskbar strip (100 DIP), 13 px base regular Segoe UI Variable Text with original font fallback. Hover and dashboard use the same original theme and text rendering, but not BatteryHub's original layered blur/cross-fade animation. History remains session-only; account identity is not persisted.
- Ten Rust tests expected. Windows compilation and live UI/hover verification still required. Native host remains limited to the previously verified Windows build and horizontal StackPanel. To roll back, stop QuotaHub safely, then restore the 0.3.0 ZIP; no BatteryHub changes.

## 0.5.0 — local history, hover refinement and preferences

The 0.4.0 release compiled and passed ten Rust tests and both native checks on the owner's Windows system. The 0.5.0 revision leaves all 17 native adapter files and the original BatteryHub `gui.rs` byte-identical. It adds:

- Non-activating hover cards with 140 ms fade-in / 120 ms fade-out, a short grace period, and an existing card reused when crossing between quota items. Moving over the card's graph selects the nearest observed reading within three minutes; otherwise the chart says there is no reading. This is an opacity animation, not a port of BatteryHub's original blur/cross-fade renderer.
- History charts now offer 1h, 6h, 24h, 3d and 7d. Quota reset transitions are marked only when a renewal was actually observed. Connection checks use each sample's configured cadence, plus 30 seconds of tolerance. There is no estimated future consumption. The dashboard always shows remaining quota, even if the taskbar is configured to show used quota.
- Local settings via the dashboard Settings button or widget context menu: 30/60/120/300 second polling, remaining/used taskbar values, hover toggle, persistent history, low quota threshold 5/10/25%, low quota notifications and confirmed renewal notifications. Notifications default to off. They use the same temporary Shell notification-area icon approach as BatteryHub; Windows may suppress notifications under Do Not Disturb. The temporary icon is removed after 60 seconds or at exit. Notifications compare two successful readings from the same identified account; no notification is generated on the initial sample or at a predicted reset time.
- History defaults to on, with up to 7 days / 20,160 actual samples for the active identified account. `LOCALAPPDATA\QuotaHub\settings.json` and `LOCALAPPDATA\QuotaHub\history\<scope>.json` are separate from BatteryHub. The scope is a SHA-256 pseudonym derived from the account email, optional account/workspace IDs when supplied by Codex, and plan; the email itself is not saved or displayed. This is pseudonymization, not encryption. If Codex does not return an email, only the current reading is kept to avoid mixing accounts. A separate workspace can only be distinguished when its identifier is returned. History is not imported from 0.4.0 session memory. Settings allow turning off writes or explicitly deleting all local history files (with confirmation); disabling writes alone does not delete files. Inactive-account files remain until cleared or that scope is used again.
- Six additional Rust tests (16 total expected) for storage replacement, settings normalization, scope exclusion from probe output, quota notification transitions, saved point validation and cadence-aware connections. The portable native protocol test passed with GCC (`-include initializer_list` for GCC's header requirement). Rust/MSVC and live GUI behavior must be validated on Windows; the current build is not a tested release. Cargo will download the public `sha2` dependency if missing. No changes to the read-only RPC allowlist.

Update: safely stop the previous version with `Stop-QuotaHub-Xaml.ps1`, extract this archive over the existing development directory and run `Start-QuotaHub-Xaml.ps1`. The existing exact PDB and taskbar.dll safety checks remain. Roll back by stopping QuotaHub and restoring the 0.4.0 ZIP; local settings/history remain separate and are ignored by that version. The original BatteryHub is unchanged. Spanish localization, a full standalone settings window, original blur/cross-fade, autostart, positioning controls, build compatibility and distribution installer are not yet implemented.

## 0.6.0 — taskbar layouts and hover parity (experimental)

This version retains the isolated, StackPanel-only native adapter and the existing build/PDB safety checks. No BatteryHub installation files are modified. New settings are backwards-compatible with the 0.5.0 JSON file.

Right-click a QuotaHub counter → **Taskbar layout (XAML)**:

- **Grouped · horizontal**: both quotas in one horizontal widget.
- **Grouped · vertical**: two rows inside one widget; only available when grouped.
- **Individual counters**: distinct XAML modules, with separately saved logical positions.
- **Use clock and calendar icons**: swaps text labels for Segoe Fluent Icons (MDL2 fallback).
- **Reverse counter order**: changes the order within the group or modules sharing an anchor.
- **Lock position (uncheck to drag)**: disable to move the group or independent modules. Dragging uses BatteryHub's existing insertion-marker protocol. It moves between supported native groups, not arbitrary pixels inside Windows-owned collections.
- **Reset positions and lock**: returns the widget to the default anchor and locks it.

Hover plate uses the original BatteryHub color/opacity and 4-DIP radius; grouped mode highlights the whole strip, individual mode only the module. Hover geometry is now specific to each counter, including vertical and separated layouts. The original `cardfx.rs` is included verbatim from Personal-XAML commit `23cbd94`; its half-resolution blur is used for card transitions, with the original 160 ms opening, 110 ms closing, 130 ms cross-fade and 300 ms away grace. QuotaHub still uses its existing layered-window presentation rather than the original full per-pixel animated compositor; exact visual equivalence is not claimed. The blur upscale is simplified. No new quota calls are issued by these mouse events.

Validation: portable native protocol test passes under g++ with `-include initializer_list`. Four new layout tests and the original cardfx tests are included. Rust/Windows compilation and all interactive behaviors need local validation, especially switching layouts, drag positions, coexistence and returning to grouped mode. The XAML adapter and gui.rs are unchanged from 0.5.0. If native layout becomes unstable, stop QuotaHub via Stop-QuotaHub-Xaml.ps1 and revert to the previous release; the standard tray fallback remains available. This preview still targets the specific matching taskbar.dll/PDB in the user's environment, not arbitrary Windows builds.


## 0.7.0 — original BatteryHub card and menu rendering

- `win_card.rs`: original BatteryHub premultiplied Canvas, ClearType mask and font creation, and per-pixel layered Surface, adapted to quota data. Card is 300 × 304 DIP, exact 16-DIP padding, original 16/15/30/12 pixel fonts and weights, 8-DIP corners, translucent background and border, original 80-DIP dotted chart lane. History is measured only, without a simulated battery-style forecast. Uses original `cardfx::compose_card` with separate blurred content layers, 160/110/130 ms animation timing, linear closing alpha, cubic opening slide (10 DIP), interpolated position on cross-fade, 8-DIP gap and 300 ms away grace. Rapid transitions are handled using the more visible cached layer when available. Same core renderer and timing, but the Windows visuals must still be verified; the composition is simplified to a fixed-sized card instead of the original union of two differently sized cards.
- `win_menu.rs`: original BatteryHub `ModernMenu` / icon renderer / dark theme selection. Menu layout is reorganized: Dashboard, Refresh quotas, Appearance, Refresh interval, Notifications, History, Exit. Appearance has individual/group layouts, icon/text toggle, order, percentage mode, hover cards, position lock, Place after BatteryHub and Reset position. Dark/light follows Windows taskbar theme. Native menu keyboard and submenu handling remain Windows-owned.
- Grouped horizontal strip is 104 DIP instead of 116; each module 52 DIP instead of 58, vertical width 54 instead of 62. Label/value gap 2 instead of 3 DIP. Hover plate uses original inset/colors/radius. Default icons and unlocked movement are applied once on upgrade from settings without a `defaults_revision` field; other existing preferences and positions are retained. Subsequent icon and lock choices persist.
- Fix positioning: the older QuotaHub excluded all BatteryHub roots from anchor candidates. A reserved logical anchor 4095 now refers to the last visible direct BatteryHub widget root (group or modules). The native index sequence is unchanged. Drag can snap after BatteryHub and the menu can request this directly. If BatteryHub is not present/visible, grouped mode falls back to the chevron and individual mode falls back when building modules. This does not guarantee arbitrary positions within Explorer groups or continuous following of a moving BatteryHub; test reordering and restarts on Windows. Only two adapter files were changed; the protocol is unchanged and the Grid rejection and exact build/PDB safety checks remain. The peer is never removed or edited. Individual preview no longer snaps its marker to the other quota when far away.
- `gui.rs` and `cardfx.rs` remain byte-identical to the original user-provided BatteryHub Personal-XAML commit. The new menu and card source portions are derived from that same GPL-3.0-or-later code. Preserve upstream credit and LICENSE. No changes to Codex read-only requests, accounts or history storage.
- Windows Rust/MSVC compilation and live menu/card/drag behavior require validation. Portable protocol test includes reserved-anchor round trips. No new installer or auto-start feature in this update. Use the same start/stop scripts; if needed, restore 0.6.0. For a build without attaching, use `Start-QuotaHub-Xaml.ps1 -BuildOnly`. For rollback after placing after BatteryHub, reset position in Appearance first (or edit only the two QuotaHub settings anchors to -1 while stopped); older versions do not understand the peer anchor. BatteryHub is not modified.

## 0.8.0 — continued native parity

Compared against BatteryHub Personal-XAML commit `23cbd94`, specifically `src/bin/taskbar.rs` (`Fonts`, `paint`, `hover_pixels`, `show_card`, `card_frame`, `away_step`, `card_mouse`) and `src/dashboard.rs` (mouse tracking and hit handling).

- Taskbar now uses BatteryHub's original cropped ClearType `mask`, `make_font` and premultiplied `Canvas` for icons, text and hover plates. Original 16-DIP icon / 13-DIP text with 12-DIP fallback in horizontal mode; compact vertical mode keeps its smaller fonts. Icon-to-value gap is up to 5 DIP, reduced to fit the existing 52-DIP module, avoiding a new width/position migration. Foreground and hover colors use the original palette. Quota caution colors remain intentional.
- Hover uses the original 300 x 304 DIP card geometry, font weights, 160/110/130 ms durations, alpha and cubic interpolation. Horizontal cross-fade now uses a union bitmap of both endpoint rectangles (as in BatteryHub) and a reusable oversized backing surface. The cursor's chart hit is relative to the visible card, not the union bitmap. Card placement references the full taskbar when available, with an 8-DIP gap and work-area clamp. Idle pointer checks slow to 50 ms; 15 ms while animating. Hover content invalidates on minute and theme changes. Scrub hit area has the original 16-DIP vertical tolerance. The chart remains real historical quota readings, not a battery-style forecast.
- Right-click adds separate 5-hour and weekly submenus with direct Overview, History and Statistics links. Appearance has distinct Layout and Counter style submenus, explicit mutually exclusive icon/text and remaining/used choices. Position is a top-level submenu. Existing saved preferences are retained; default icons/unlocked remain unchanged. The prior `Place after BatteryHub` implementation is unchanged and still needs validation if not already tested.
- Dashboard gets native pointer feedback on controls/tabs, mouse leave tracking and observed-reading crosshair tooltips on graphs. Shared tested hit geometry rejects clicks in gaps between range buttons and blocks disabled refresh. No data is fabricated in chart gaps.
- Three new pure Rust unit tests cover fade endpoints, cross-fade union geometry, and dashboard hit regions. The portable C++ protocol test was executed successfully with GCC. The entire native adapter, `gui.rs`, `cardfx.rs`, `win_menu.rs`, RPC layer, and stored settings format are unchanged from 0.7.0. Windows compilation and visual validation remain required. No claim of pixel-identical animation, runtime memory benchmarks, or compatibility outside the supported taskbar build is made.

Suggested QA: switch quickly between counters, re-enter during fade-out, move across the gap to a card, hover a chart point and an empty period, compare card position and glyph weights alongside BatteryHub, inspect all menu submenus, test 0/1/99/100 percent when naturally observed, check horizontal/vertical/individual layouts and place after BatteryHub. No quota reset or model turn is required. Stop QuotaHub and restore the 0.7.0 archive if a regression occurs. BatteryHub remains untouched.


## 0.9.0 — dashboard animation and visual settings

- Original BatteryHub `gui::Tween` (unchanged source): 220 ms tab underline glide; 450 ms left-to-right reveal of observed graph data on opening, quota, tab or interval changes. Animation timer runs at 15 ms only during transitions, and stops at completion or when the dashboard closes. Existing gaps and reset boundaries remain visible; no synthetic data. The dashboard layout remains fixed-size and this is not yet a complete port of BatteryHub's cached chart overlay.
- A graphical Settings page in the dashboard, available from its Settings button and the context menu. Same theme, fonts, cards and buttons as BatteryHub. Explicit layout, icon/text, remaining/used, order, lock, hover, position, interval, history and notification controls use the same persisted commands as the native menu. Position actions disabled if native integration is not ready. Preview reflects current quota and layout settings (schematic, not a pixel-identical taskbar render). Back and Escape return to the last dashboard tab. No credential handling or additional RPC operations.
- Shared settings-control geometry and one additional portable Rust test for hit regions. GUI, cardfx, native adapter, quota RPC, history and settings schema unchanged. Native portable C++ protocol test passed on Linux (GCC); Windows Rust/MSVC compilation and live rendering are not verified here.
- The previous version's native peer positioning and hover animations are unchanged. Validate those separately; no claim that both programs are now pixel-identical. Startup, installer, translations and broader taskbar compatibility remain pending.


## 0.10.0 — dashboard cache, sizing and optional startup

Compared with the original BatteryHub dashboard `render`, `WM_SIZE`, `WM_GETMINMAXINFO` and `WM_DPICHANGED` handlers. The dashboard now keeps a reusable DIB base and a separate chart cursor overlay, releases both on close or DPI change, and redraws the underlying chart only on content changes or animation frames. Cursor movement inside the chart copies the cached base to the reusable overlay, then draws only the cursor/tooltip. The overlay shares the base's time origin and chart geometry. Window size and mouse input use the same centred logical viewport. The dashboard supports native resizing/maximize, minimum tracking size limited to the monitor work area, and DPI change handling. Unlike BatteryHub's fully responsive panel, this scales its fixed logical layout and leaves margins on different aspect ratios; it is not yet identical. The settings preview now uses the same logical counter widths as the actual widget. Status and stale reset-credit presentation are clearer.

Four new Rust tests for viewport/hit mapping and shared chart geometry. Original `gui.rs`, `cardfx.rs`, menu, XAML sources and RPC remain unchanged. Portable C++ protocol check passed on Linux; Rust/Windows compilation and UI behavior remain unverified. No benchmark measurements yet.

After a successful normal build, `Start-QuotaHub-Ready.ps1` launches existing binaries without recompiling or a separate blocking probe. With `-TrayOnly` it uses the ordinary notification area. It checks the same taskbar DLL and PDB hashes before starting the native host, which still performs its independent preflight. On mismatches it uses tray mode. To opt in to sign-in startup: `Set-QuotaHub-Startup.ps1 -Action Enable`; `-Action Status` inspects the shortcut; `-Action Disable` removes it. No startup entry is created by installation/extraction. Uses the current user's Startup folder; no elevation, no execution-policy bypass and no changes to BatteryHub. The startup shortcut points at this preview directory, so disable it before moving/removing the directory. The launcher is not an installer or a persistent host supervisor. Reattachment after all types of Explorer restarts, watchdog expiry, multi-monitor XAML layout and arbitrary Windows releases are not validated. `Stop-QuotaHub-Xaml.ps1` remains the graceful stop path for both native and quick-launch tray modes.

Recommended QA: build and run normally; maximize, restore and resize the dashboard; check button and tooltip hit regions after resizing; move the dashboard to a monitor with another DPI; close/reopen; compare graph cursor with BatteryHub; stop and quick-launch without rebuilding; optionally enable/status/disable startup. Test native positioning separately (unchanged since 0.7).

## 0.11.0 — Per-counter preferences

Right-click > 5-hour limit / Weekly limit: choose icon or text, used or remaining, hover card, warning threshold, low quota and renewal notifications independently. Use shared defaults resets only that counter's overrides. Shared settings remain defaults, not forced overrides. Preferences follow the quota identity even when reversed or moved. The dashboard and hover continue to display remaining quota for a consistent history. The tray fallback displays numeric icons regardless of the chosen label style. Graph scrubbing only selects a reading within its recorded cadence. No changes to the Explorer adapter, authentication or history format.

Windows QA: set different values for both counters, reverse order, switch grouped/vertical/individual layouts, restart and confirm settings persist, restore one counter's defaults, verify hover and thresholds separately, confirm coexistence with BatteryHub.

## 0.13.0 — Hover geometry and quota diagnostics

332-DIP hover width (intentional wider layout), shared logical chart hit-testing and DPI-independent time mapping. The hover exit grace period is 300 ms, as in the BatteryHub reference. The probe supports `--diagnose`, which emits only normalized quota data and numeric fields from the recognized Codex buckets. An explicit valid `remainingPercent`, if actually provided, takes priority; when only `usedPercent` is provided, the complement is used. Do not manufacture a 1% reading when the backend reports 100% used. Windows validation is still required.

## 0.14.0 — Taskbar hover plate geometry

The taskbar widget now uses the measured taskbar client height (same 24–64 DIP clamp as BatteryHub, subject to the 256 pixel bridge limit), in all three layouts. On a 48-DIP taskbar the highlight is 40 DIP high rather than 24 DIP in horizontal/individual mode. Both the bitmap and hit rectangles use the same height. The information card returns to 300 × 304 DIP. The quota diagnostic is retained; no change to quota calculation. No C++ adapter modifications. Windows compilation and visual verification required.

## 0.16.0 — Native hover parity
- Based on 0.14.0; the intervening 0.15 archive had an incorrect root and did not change the taskbar hover. Card remains 300 × 304 DIP.
- Measured ink widths, 8-DIP outer margins, 14-DIP inter-item gap, 5-DIP icon gap, half-gap hit partitions and individual hover plates follow BatteryHub taskbar.rs. Rendered hit rectangles are reused for input mapping.
- Native leave events start the original 110ms fade immediately; legacy geometry fallback retains 300ms grace. Re-entry explicitly cancels a running fade.
- Windows compilation/visual validation pending. No changes to the native C++ host or quota parser.

## 0.17.0 — Counter settings and usage access
- Settings now has General, 5-hour limit and Weekly limit pages, with per-counter icon/text, percentage, hover, warnings, renewal, thresholds and reset-to-shared-defaults. The new pages use the same command IDs as the existing menu and preserve quota identity and saved settings. Back/Escape return to the dashboard. The dashboard and menu link to the official ChatGPT usage overview, opening the browser only on request.
- Account information explicitly labels the optional API count as available quota resets, not paid credits. Missing counts remain unavailable. No additional endpoints, no new authentication logic, no resets initiated, no quota rounding changes. The current 0% matches the official web overview.
- Reuse the hover font cache and compositor surface across successive card openings, like the BatteryHub reference. The window is still destroyed when closed; cached drawing resources are released on application exit. Keep current content on native leave instead of rebuilding it for the fade. No changes to the C++ adapter or taskbar layout.
- Two new Rust tests cover per-counter settings command routing and navigation/usage-link hit geometry. Windows compilation and visual QA required. The dashboard remains proportionally scaled rather than responsive; native drag animations and localization are outstanding.

## 0.17.0 consolidated launcher and QA package

Includes the registered Microsoft Store Codex discovery hotfix and the existing 0.17.0 source without Rust or C++ changes. A previously built 0.17.0 candidate can be launched with `Start-QuotaHub-Ready.ps1` without recompilation. `Measure-QuotaHub.ps1 -Seconds 90` samples resident process CPU and memory, not Explorer or transient Codex subprocess costs. Optional current-user startup remains available using `Set-QuotaHub-Startup.ps1 -Action Enable`. The experimental host retains a 24-hour watchdog and exact taskbar DLL/PDB compatibility checks; this is not a general Windows installer. The official usage page and both local App Server executables agreed on 76%/0% during the owner's diagnostic. No quota calculations have been changed.

## 0.18.0 — Shared history and refresh benchmark

The UI and history now share an immutable reference-counted vector. A new reading uses copy-on-write when another view still holds the prior snapshot. Repeated panel updates no longer clone the whole seven-day history. The saved JSON format, account scope, retention, quota parser and native host are unchanged. A regression test checks snapshot isolation and serialized compatibility.

Optional `Measure-QuotaHub-Refresh.ps1 -Runs 2` measures isolated read-only probes and samples only their direct Codex child processes. CPU and peak memory are lower bounds; short-lived children can be missed, and wall time includes observation overhead. It does not measure Explorer. Windows validation is required.

## 0.19.0 — Optional adaptive refresh

Settings > General > Adaptive refresh (also in Refresh interval menu). Off by default for predictable freshness. When enabled, after five minutes without input in the current Windows session, refresh at five-minute intervals; opening a panel, resuming input or a reset approaching restores the selected interval. Manual refresh still takes priority; network failure backoff is preserved. The app reads only elapsed input-idle time via Windows, not keystrokes or mouse content. Quota may still change remotely while idle, so readings can be older in adaptive mode; last sync remains visible in dashboard. History uses the planned cadence and no quota is inferred. No changes to parser, native adapter or credentials. Four new Rust tests; Windows compilation and runtime verification required.

## 0.20.0 — Animation preferences and visual consistency

- Animation preference in Appearance and Settings, enabled by default. Also checks the Windows client-area animation preference at transition boundaries.
- Consistent clock/calendar glyphs across the taskbar, hover, dashboard and menu.
- Consistent threshold-based warning colors (no extra orange band).
- No changes to the native adapter, polling or quota parser. Windows compilation and interactive QA required.

## 0.21.0 — Language preview

English remains the default, Spanish is selectable in the context menu and Settings > General. UI labels, main dashboard, hover cards and notification messages are localized; raw diagnostic errors and scripts remain English. Preferences are backward compatible. The native XAML host and quota RPC are unchanged. Windows build and visual clipping checks are required. Four new portable Rust tests.

## 0.22.0 — Dashboard rendering and app icon

- Present completed dashboard pixels without first erasing the client area; paint only uncovered margins.
- Skip unnecessary chart repaints when the cursor moves vertically at the same horizontal position.
- Embed the new multiresolution QuotaHub icon in the executable and dashboard window. The original editable SVG is included in `res/`.
- Quota collection, history, XAML adapter and original BatteryHub drawing modules unchanged.

## 0.23.0 — Chart cleanup

Dashboard gradients are composed in one pass before drawing merged stepped traces. Real sampling gaps and reset boundaries remain disconnected, with no extrapolation. Overview uses an observed time range (1–24 hours) when history is short; History adds an explicit Observed option alongside fixed ranges. Cursor and plot share the same time window. No quota or Explorer adapter changes.

## 0.24.0 — Chart continuity

Short gaps with matching reset timestamps receive dashed visual guides, capped at 300 seconds (390 seconds at adaptive cadence). Unchanged endpoint values share the continuous gradient; changing values use a dashed interpolated guide with a matching gradient. Long outages, missing values, renewals and unknown reset identity are not bridged. Guides do not create measurements, change statistics, or modify saved history. Both dashboard and hover use the same gap rules.

## 0.25.0 — Renewal guides and conservative exhaustion estimate

Both chart views use measured step geometry, short dashed sampling bridges, muted dashed guides for same-window gaps up to 30 minutes, and blue dashed connectors for observed quota increases with a new reset identity. No exact reset event time is inferred from a pair of observations. Long gaps retain unfilled areas and gaps over 30 minutes remain disconnected. The dashboard uses green for measured traces for both windows, reserving blue for renewal connectors. Only the newest and isolated samples are marked.

The overview replaces the redundant Window tile with Estimated time left. The estimate uses only the contiguous measured suffix of the current window (at most 60 minutes, at least 15 minutes, five samples and three percentage points of consumption). Stale data, gaps, and incompatible reset identities invalidate it. If projected exhaustion would be after the next reset, the tile reports After reset, not a precise forecast. Interpolated display guides never participate in the estimate or change saved history.

## 0.26.0 — Hover forecast and bounded diagnostics

The hover chart uses a past/now/future axis only if the current quota has a fresh, sufficient measured trend. Dashed estimates stop at exhaustion, renewal or the chart horizon. Future points are never saved or included in historical statistics.

Host diagnostic appenders stop routine output at approximately 8 MiB; lifecycle messages have an extra MiB. This is a best-effort cap across concurrent appenders. The existing host log is reset at launch as before. Publisher tracing is off by default; use `Start-QuotaHub-Xaml.ps1 -VerbosePublisherTrace` to enable it. The old publisher log is retained unless explicit tracing is enabled again. No readiness gate, heartbeat behavior or watchdog was changed.

## 0.27.0 — Dashboard forecast

The overview chart uses the existing fresh, conservative projection when available. Its past/now/future time axis is shared by rendering and pointer lookup. The measured area ends at the current time; the unfilled dashed future line stops at the predicted exhaustion, renewal or the chart horizon. Hovering future points shows explicitly estimated values, or no forecast beyond the valid interval. The History and Statistics tabs remain measured-only. No saved history, quota reads, polling or native adapter changes.

## 0.28.0 — Responsive dashboard

The usage pages use the full client surface at the native DPI whenever room permits. Width is distributed among the summary/statistics tiles; the chart expands vertically and horizontally and the account panel follows the bottom edge. A narrow tall client (under 840 logical px wide and at least 824 tall) switches the tiles to two columns and uses a second chart-header row. Smaller windows fall back to fitting the standard layout without clipping. Settings keep their fixed layout at native DPI or fit down on a small screen; they do not scale up. Painting, pointer lookup and button hit tests share the same responsive geometry. Fonts are retained across ordinary resizes when the scale is unchanged. No changes to quota data, history, forecast, hover, or native adapter. Windows validation is still required.

## 0.29.0 — Grouped taskbar motion

Grouped horizontal counters now slide to their new positions and interpolate the strip width over 220 ms, using the cubic ease-out from BatteryHub's `motion` implementation. Glyph dimensions are unchanged; positions are tracked by quota identity and anchored relative to the right edge. Repeated changes start from the last published pose. Glyph masks are cached during each transition; the 15 ms timer runs only while a transition is active, never requests quota data, and is cancelled if the native slot is lost. Windows' client animation preference and QuotaHub's own animation toggle are both respected. Counter-specific hover and click selection are suppressed during motion (click opens the dashboard without choosing a new quota), so crossing counters cannot select the wrong quota.

This is a conservative first stage, not complete parity: native individual-module drag, changes between grouped/vertical/individual layouts, anchor changes, DPI changes, and transitions while a hover is active remain immediate. BatteryHub's moving-glyph blur is not ported here. The native Explorer adapter, readiness gates and quota engine are unchanged. Validate visually on Windows before treating this as stable.

## 0.30.0 — Measured usage statistics

Statistics now shows seven rolling 24-hour buckets (age in days), using only connected measured pairs for the selected quota. Each complete interval is assigned to its later reading, including intervals that cross a bucket boundary; no time-of-consumption precision is inferred. Renewals, outages, missing values and display-only chart bridges are excluded. A dash means no valid measured interval, while zero means observed unchanged quota. Totals are percentage points, not tokens, and can exceed 100 across multiple quota windows. The header shows measured hours/minutes and percentage points per covered hour; this is a historical pace, not a forecast or a rate over all elapsed time. Overview and History retain their original charts. No changes to polling, saved history or the native adapter.


## 0.31.0 — CSV export

History and Statistics now offer an explicit Export CSV button. The Windows Save As dialog exports both quotas, across the available last seven days (not just the visible chart range). Each row contains a recorded UTC time, Unix time, sampling cadence, remaining/used percentages, and UTC renewal timestamps. Missing quota fields are empty. Used percentages are derived as 100 minus remaining; no forecasts, interpolation, account IDs, auth data or diagnostic logs are exported. Export is user-initiated only, does not change history settings, and requires a .csv file path. The dialog confirms replacement and distinguishes cancellation from failure. If the recorded snapshot is replaced during the dialog, retry. Windows build and interactive dialog validation are pending.

## 0.32.0 — current-user startup control

Settings > General > Start with Windows toggles the existing current-user `QuotaHub.lnk` via the opt-in startup script. No entry is created automatically. Existing shortcuts are recognized; no duplicate settings flag is saved. The control reports shortcut registration, not Windows Startup Apps approval (Windows may disable it). The script runs in a hidden worker without elevation, execution-policy bypass or recompilation. The ready launcher retains its exact DLL/PDB checks and tray fallback. If scripts or Windows PowerShell are unavailable, the control is unavailable; execution failures are reported. The preview must remain in its existing directory. Test enabling/disabling, reopening settings, restarting/signing in, Windows Startup Apps approval, and BatteryHub coexistence. Do not publish as a general installer yet.

## 0.33.0 — dashboard monitor preference

General settings has a Dashboard monitor control. Click to cycle through the active Windows GDI display names (DISPLAY1, DISPLAY2, etc.) and Follow cursor. The selected display is persisted locally and used when a new dashboard window is created; close and reopen the dashboard to apply it. The numbers are GDI device IDs, not guaranteed to match the numbers in Windows Display Settings and can change after display reconfiguration. An unavailable display falls back to the cursor monitor without overwriting the preference. The dashboard remains manually movable. Native taskbar placement is still limited to the primary Shell_TrayWnd; hover placement and Explorer guards are unchanged. No multi-monitor injection or secondary taskbar support is claimed. Test with multiple monitors, mixed DPI, negative desktop coordinates, disconnection and reconnection.


## 0.34.0 — Windows distribution foundation (tray-only)

- Maintainers can run `./Build-QuotaHub-Package.ps1` on Windows with Rust/MSVC to build the x64 tray application, a GUI launcher, a portable ZIP and SHA-256 manifest. Cargo test generates/resolves Cargo.lock before the locked release build. The corresponding source ZIP and GPL license are included. Use a clean checkout and review the source before publishing.
- Optionally supply `-InnoCompiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'` (Inno Setup 6.3 or later) for a per-user setup EXE with Start menu entry, optional desktop entry, and uninstall support. It does not elevate, restart Explorer, or start the program without explicit selection. Uninstall retains settings/history and only removes an owned startup shortcut.
- Packaged `QuotaHub.exe` locates the registered Codex Desktop package using the existing constant discovery routine, then runs the tray binary without a console. No manual PowerShell or compiler for users. Startup uses the packaged launcher when available; restricted script policy may still block changes from settings.
- The source development workflow is unchanged; this package intentionally excludes the experimental native host, DLL, and PDB. Native integration remains separately gated by the exact taskbar and symbol identities. No side-by-side dev and installed instances. No automatic updates or signing yet.
- Packaging scripts, launcher, and installer have not been compiled or executed on Windows in this revision. Validate fresh install, upgrade, uninstall, startup and Store discovery before release. The existing 110 Rust tests are expected to remain; no additional tests claimed.

## 0.35.0 — optional native portable packaging

The normal package and Inno installer remain tray-only. `Build-QuotaHub-Package.ps1 -NativePreview -PdbPath <matching-local-PDB>` generates a distinct native portable package with the existing adapter and supervisor. No local PDB is shipped. Provision the exact matching symbol using `Enable-QuotaHub-NativePreview.ps1` inside the extracted package. The launcher checks both hashes before requesting native mode; the existing host repeats validation. Missing or incompatible files fall back to the tray, and `--tray-only` explicitly disables native mode. No automatic symbol acquisition, installer support for native mode, auto-updates or wider Windows support yet.


## 0.36.0 — consent-based Microsoft symbol acquisition

The native portable launcher offers a one-time download when the taskbar DLL
matches the pinned hash and the local PDB is missing or invalid. The user may
decline (default); explicit retry is `QuotaHub.exe --download-symbols`. A normal
tray package or `--tray-only` never requests symbols. The existing host still
checks the exact build, DLL, PDB and GUID/age independently. The downloader
checks build 26300.9818 and taskbar SHA-256 before any request, uses the fixed
Microsoft public symbol URL for GUID 8645A6F8-C08F-C8A1-8DAC-D4B77CF1E2EE,
age 1, and verifies exact length 7548928 and SHA-256 before local promotion.
The system curl executable uses HTTPS only, a 10-second connection timeout and
45-second total transfer timeout. Temporary files are removed on exit; cached
matching symbols are reused, and download failure leaves tray fallback.
`Enable-QuotaHub-NativePreview.ps1 -Download -VerifyOnly` forces a real download
into a temporary file, checks the pin, and removes it without changing installed
files or stopping the development instance. This is a diagnostic only; it does
not test the GUI prompt or native visibility. `-Download` provisions a native
package with QuotaHub stopped. Existing local `-PdbPath` is retained. No automatic
network access in the development workflow, no broader OS compatibility, no
updater or symbol redistribution. 112 Rust tests expected including launcher
unit tests (104 library, 6 integration, 2 launcher). Windows compilation, actual
symbol availability and packaged GUI behavior are pending validation.

## 0.37.0 — launch and shutdown diagnostics

Interactive launches require a normal non-elevated token; scripts, the tray, GUI launcher and native service refuse elevated launches. Recovery stop requests remain allowed from a matching-permission shell. Stop requests report missing windows or rejected messages, and the stop script refuses unidentified or different-installation processes. Native service logs the bounded publisher wait reason on change or every 30 seconds; existing hash, peer and presentation checks are unchanged. No force termination or Explorer restart is performed. Windows live validation is required.

## 0.38.0 - abandoned mapping isolation and reader cleanup

A live diagnostic on 0.37 showed a v4 named section still carrying the old
publisher PID 7900, requested=1, state=Traditional, after the new publisher
started with PID 4992. The old mapping is deliberately not overwritten.
The native publisher, host and adapter now share a fresh v5 section and
notification namespace (wire version remains 5). Existing identity, inactive
recovery, hash, session and presentation checks are unchanged. The reader
explicitly unmaps the view and closes its handle before FreeLibraryAndExitThread,
which does not unwind local C++ objects. This addresses a concrete handle leak.
The abandoned v4 section may remain until Explorer naturally exits; it is not
used by 0.38. No Explorer restart, remote memory edits or forced shutdown.
All three native components must be rebuilt together. Do not mix old and new
binaries. The namespace test is portable; actual Windows attachment, clean
release and repeated restart need live validation.

## 0.39.0 — offline update staging foundation

Both portable variants now include `package.json` (schema, version, product,
architecture, channel) and `Prepare-QuotaHub-Update.ps1`. The maintainer can
verify a newer package against a separately trusted SHA-256, or stage it into a
fresh versioned directory under `%LOCALAPPDATA%\QuotaHub-UpdateStaging`.
The preview accepts only the known package file layout, bounds compressed and
uncompressed sizes, rejects duplicate/traversal/link entries and refuses same
versions, downgrades and channel changes. The digest and archive are checked
using one open file. Existing files, processes, settings, symbols and shortcuts
are not replaced; a staged candidate must be reviewed and switched manually.
No native adapter or IPC changes in this version. No network fetch, release
repository, signature, automatic installation or UI updater exists yet. SHA-256
from an untrusted download alongside a package is not proof of authenticity.
For a real local build only, the generated checksum is suitable for smoke tests.

```powershell
.\Build-QuotaHub-Package.ps1 -NativePreview -PdbPath <matching-local-PDB>
.\tests\Test-UpdatePreparation.ps1 -Channel native-preview -Package <new-portable-zip>
```

The smoke test checks the valid package, wrong digest, equal version, downgrade,
wrong channel and traversal. In a packaged folder, version/channel come from
its own `package.json`; source development requires explicit `-CurrentVersion`
and `-Channel`. `-VerifyOnly` leaves no staged copy. Actual PowerShell execution
and the Windows builds need validation on Windows. Remote release checks and
safe activation/rollback remain future work; no update is applied automatically.

## 0.40.0 — individual module width motion preview

Individual mode now interpolates module-local widths and ink positions using
the existing 220 ms cubic ease-out and the app/OS animation preference. Each
module retains its quota identity and exact non-overlapping crop in the bitmap
atlas; ink is never stretched and a growing crop is clamped to the new ink
width. A stationary module retains its width. Anchor changes, drag/reorder,
mode transitions, theme/DPI/height changes and active hover use the final
geometry directly. If the verified slot is lost during motion, the animation
settles to its final geometry and retains the existing tray fallback. No C++
adapter, IPC protocol or drag coordinator changes. This is not animated native
drag/reordering; those transitions still snap. Four pure Rust geometry tests
added; Windows compilation and visual QA are required. Version metadata and
the existing offline-update smoke test are advanced to 0.40.0.

## 0.41.0 — idle diagnostic sampling

Owner baseline on 0.40.0, 90 seconds idle: 23.72 MiB summed mean resident
working sets and 4.90 MiB private memory for the two QuotaHub processes;
BatteryHub 16.00 and 3.78 MiB respectively. Machine CPU rounded to 0.00%
for all four processes. Shared pages may overlap; Explorer and temporary
Codex processes are excluded.

Unchanged healthy XAML geometry/visibility diagnostic records are sampled
no more than once per minute per stage. Frame changes, slot movement,
recovery, failures and lifecycle transitions retain immediate diagnostics.
The native geometry checks, render calls, heartbeat, IPC, identity checks,
quota polling and existing bounded log limits remain unchanged. This reduces
repeated log serialization and file opens; savings must be measured on Windows.
The portable C++ protocol test also checks the diagnostic sampling gate.

## 0.42.0 — offline update security hardening

Static review notes: `packaging/SECURITY-REVIEW.md`. VerifyOnly now validates
actual bounded decompression of every required file; package metadata is
strictly typed and bounded. Five malformed-package cases extend the existing
six-case smoke test. No remote updater or installation is enabled. Native
adapter, IPC, and performance changes from 0.41.0 are retained unchanged.
Windows PowerShell execution and Rust/MSVC compilation remain to be validated.
