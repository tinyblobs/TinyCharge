# TinyCharge

Stops the GIGABYTE AERO X16 1VH from charging past 80%. Rust without the standard library: plain Win32
and GDI+, no dependencies, no driver, no Gigabyte software.

- `src/limit.rs`: the rule. On is stop (0x65) = 80, then policy (0x64) = 4. Off is stop = 100, policy = 0.
  Every change is read back.
- `src/hardware.rs`: the firmware calls, the model check and the saved choice (`HKCU\Software\TinyCharge`, `Limit`).
- `src/main.rs`: window, tray icon and the sign-in task. The setting is checked at start, on wake and on
  Windows power changes. Nothing runs while the panel is closed.
- `src/blob.rs`: the character.
- `res/`: icon and manifest. `tools/draw.rs` draws the character as SVG and `tools/ico.rs` packs PNGs into the icon.
- `build.rs`: puts the icon, manifest, name and version into the exe.

## Build

Run `build.cmd`. It needs only Rust with `rust-src`: an installed one, or a portable one in a folder called `rust` next to this app's folder.
The version is in `Cargo.toml` (and `Cargo.lock`). Exit the running TinyCharge first.

Unit tests: `rustc --edition 2021 --test tests.rs -o checks.exe`, then run `checks.exe`.

## Good to know

- "Start with Windows" is the scheduled task `TinyCharge`, because the app needs administrator rights.
- It calls the firmware by GUID through Windows' own ACPI driver. Gigabyte's GB_WMIACPI classes only exist
  while Gigabyte software is installed, so without it they fail with 0x80041002.
- The battery controller holds the level by itself, so there is no need to switch the limit up and down.

## References

- https://github.com/goodeesh/GigaMate (0x64/0x65 on the 1VH)
- https://github.com/siksar/aero-eg61h (1VH with BIOS FB0A)
- https://github.com/datar6/aero-x16-omarchy (the controller's own hold)
- https://github.com/CHEYSOFF/OpenAorus (why the WMI classes go missing)
