# Installable native `.fpapp` applications

Status: **implemented and hardware-tested**
Container version: `0`
Runtime ABI: header generation `1`; compatibility is the major/minor pair
`FPAPP_ABI_MAJOR` / `FPAPP_ABI_MINOR` in `libfp/src/fpapp.rs`

## Summary

This design lets a player install, replace, and remove community applications
without replacing the complete Faderpunk firmware image. The Configurator's
existing **Apps** page shows eight app slots. A player selects a `.fpapp` file,
reviews the app and its setup notes, confirms that they trust its source, and
installs it over the normal configuration connection. The app then appears in
the ordinary app catalogue and layout editor alongside built-in apps.

The implementation reuses Faderpunk's Rust `App<N>` programming model.
Community source is compiled as position-independent Thumb code against a
versioned firmware ABI and called through a small host table. There is no
bytecode language, interpreter, second app implementation,
or firmware reflash for each app.

## Motivation

Today, trying one community app means producing and flashing a different full
firmware image. That has several long-term costs:

- players must enter BOOTSEL mode and replace firmware to add or remove one app;
- every combination of community apps becomes a separate firmware build;
- app authors test a firmware fork instead of the artifact players will use;
- a community contribution is coupled to firmware registration and release;
- documentation and setup information are separated from the installed code.

FPApps make firmware a platform release and community apps independently
installable artifacts. BOOTSEL remains the recovery path for firmware itself,
but it is no longer part of the normal app workflow.

## Player experience

1. Install an FPApp-capable firmware release once.
2. Connect Faderpunk to the Configurator normally.
3. Open **Apps** and scroll to **Installed Apps**.
4. Choose an empty slot and select a `.fpapp` file.
5. Review the app name, author, and description, then confirm that the app and
   its source are trusted.
6. Install it. The Configurator refreshes the app catalogue automatically.
7. Add the app to a layout and configure it exactly like a built-in app.

Installation uses Faderpunk's USB MIDI configuration cable, so the browser
must support Web MIDI with SysEx permission (Chrome and other Chromium-based
browsers do).

There are eight independent slots. An interrupted upload leaves only its chosen
slot empty; the player can select the file and install it again. Removing an
app automatically stops all of its running instances and removes them from the
saved channel layout. Replacing an app stops its instances while the code is
swapped, then puts them back on the same channels once the same app ID is
committed to the same slot. If the upload is interrupted, or a different app ID
is installed, the instances stay removed.

There is intentionally no separate FPApps tab. Slots are installation
management, while installed applications are ordinary applications.

## Goals

- Install community apps without reflashing firmware.
- Keep one Rust source implementation for built-in and installable builds.
- Preserve the familiar `App<N>` facade for app authors.
- Support the firmware services real apps depend on, including clock, I2C,
  quantizer, MIDI, CV, gates, LEDs, parameters, scenes, and persistence.
- Make package parsing and installation bounded and allocation-free in firmware.
- Make incomplete or incompatible packages unable to enter the app catalogue.
- Keep each upload failure local to one recoverable slot.
- Carry the app manual, setup notes, and Configurator metadata with the app.
- Build every catalogued community app reproducibly into one output directory.

## Non-goals and trust boundary

- FPApps are not sandboxed. They are trusted native machine code with firmware
  privilege.
- The runtime ABI is not a stable Rust ABI. A package is accepted only by
  firmware whose ABI contract covers the one it was built against (see
  [Design decisions](#design-decisions)).
- FPApps do not replace firmware releases, BOOTSEL recovery, or built-in apps.
- Native apps are not pre-empted or fault-contained. The one backstop is the
  hardware watchdog, which resets the device and quarantines an app that never
  returns (see [Runaway apps](#runaway-apps-watchdog-and-quarantine)).
- CRC32 detects incomplete or damaged packages; it does not identify a
  publisher. The signing section is reserved but not yet enforced.
- This runtime is intended for control-rate Faderpunk apps, not audio-rate DSP.

The Configurator therefore requires an explicit trust confirmation. Community
CI should publish packages built from reviewed source; opaque contributor
binaries should not become the source of truth.

## Design decisions

### Native code compiled for a firmware ABI

Program kind `1` is a position-independent Thumb image (`ropi-rwpi`). The package
declares the ABI contract it was compiled against, and firmware checks that
contract — not which build produced the package.

**The contract is a major/minor pair** (`libfp::fpapp::FPAPP_ABI_MAJOR` /
`FPAPP_ABI_MINOR`):

- **major** changes only when something breaks apps already compiled against
  the previous value: reordering, removing or retyping a field of
  `HostV1`/`EventV1`/`CommandV1`, or redefining what an existing
  `value_kind`/`command_kind`/`blob_kind`/`event_kind` number means. Firmware
  requires an exact match, because none of these are detectable at runtime.
- **minor** changes on any additive step: a host function appended to `HostV1`,
  a newly defined `*_kind`, **or a manifest validation rule the firmware
  relaxes** — accepting a manifest shape older firmware rejects (e.g. UTF-8
  names/descriptions, previously ASCII-only). Firmware accepts any app whose
  minor is **less than or equal to** its own.

The rule is asymmetric on purpose. Newer firmware runs older apps, because
appending never moves an existing field offset and an app cannot reference a
constant that did not exist when it was built. Older firmware must refuse newer
apps, because the app may call a host function this firmware does not implement,
which would read as a garbage value rather than an error — the same reasoning
applies to a relaxed validation rule: an app built under the relaxed rule can
fail the old, stricter check on old firmware, and without the bump that reads
as a corrupt package rather than a firmware-too-old message.

`fpapp-sdk`'s `abi_layout` module mechanically enforces the first half of this
(appending to `HostV1`/`EventV1`/`CommandV1`, or to a `*_kind` module) with a
build-time assertion naming which number to bump — see its doc comment. A
relaxed validation rule is not mechanizable the same way; catching it is a
release-checklist item ("confirm `FPAPP_ABI_MINOR` covers everything added or
relaxed since the last release"), not a compiler error.

**Why not bind to the exact build.** An earlier design derived a 32-byte
identity from the firmware Git revision and required an exact match. That is
maximally conservative and has a cost that only appears once apps are in the
wild: *every* firmware update invalidates *every* installed app, even an update
that does not touch the ABI at all. A package whose identity does not match is
never published by `refresh_catalog`, so installed apps simply disappear from
the user's channels with no error. The 32-byte identity is still recorded in the
manifest as build provenance — `fpapp inspect` prints it, and `fpapp verify
--firmware-abi` checks it on request — but it no longer gates anything.

**What stops a breaking change slipping through.** The major/minor numbers are
maintained by hand, so the dangerous mistake is changing a layout without
bumping major: an app compiled against the old layout would then read every
field at the wrong offset, silently. `fpapp-sdk`'s `abi_layout` module asserts
the size of each wire struct at compile time, so any such change fails the build
with a message saying which number to bump. `HostV1` is pointer-bearing, so its
assertion is checked for the ARM target only — the SDK is also compiled for the
host by the metadata helper, where no FFI boundary is crossed.

`HostV1` also carries `abi_version` and `struct_size` in its first two fields,
which is what makes appending safe: `context` and every function pointer sit at
fixed offsets after them, so a grown table is still readable by an app compiled
against a shorter one.

**Feature level, not per-app requirement.** An app records the minor level it
was *built* against, whether or not it calls anything new — so an app built at
minor 7 is refused by minor 6 firmware even if it only uses features from minor
3. The precise alternative would record, per app, the highest level it actually
depends on. That needs build-time analysis of the compiled image (the `*_kind`
values are plain integers inlined into the binary), most tractably by having
each SDK accessor emit a marker symbol that `fpapp pack` reduces to a maximum.
It is documented in `abi_minor_is_compatible` and deliberately not built: it
only pays off once firmware versions are widely spread across users *and* apps
commonly lag the current level.

### Eight slots, no A/B slots

The final 512 KiB of the supported 2 MiB flash is split into eight independent
64 KiB slots. Each has a 4 KiB control sector and up to 60 KiB of package
data. Beginning an upload invalidates that slot. Commit writes its control
record only after all package and compatibility checks succeed.

An A/B pair would halve the useful number of apps and is unnecessary for this
recovery model. A failed app upload does not make firmware unbootable; the
player simply uploads that app again. Other slots are untouched.

### A compatibility facade, not a second app API

The community repository continues to contain the same module shape as a
built-in app: `CHANNELS`, `CONFIG`, a wrapper task, and `run(&App<N>)`. The
builder preserves the app logic and mechanically replaces only the static
Embassy task shell with an exported FPApp future. Parameter and storage
constructors receive the host reference, and the one global-config call used
by current apps is routed through the app facade.

This keeps review focused on one implementation. The compatibility facade is
also useful beyond the current catalogue: it exposes services that Heat Pump,
Grooves, and Sift do not all use today, rather than hard-coding three ports.

## Architecture

```text
community Rust source + catalog + manual
                  |
                  v
        fpapp build-community
                  |
                  v
              .fpapp file
                  |
                  v
Configurator Apps page -- config SysEx --> transactional SlotStore
                                               |
                                               v
                                  installed app catalogue
                                               |
                                               v
                                  native runtime + HostV1
                                               |
                                               v
                                    firmware App<N> services
```

The implementation is split at narrow ownership boundaries:

- `libfp::fpapp` parses and builds the bounded package container.
- `libfp::fpapp_store` owns slot transactions behind a `SlotFlash` interface;
  unit tests use an in-memory implementation.
- `faderpunk::fpapps` adapts RP2350 flash and exposes only validated installed
  metadata and native entrypoint descriptors.
- `faderpunk::fpapp_runtime` owns one running instance, its event log, host
  table, commands, persistence requests, and safe channel cleanup.
- `fpapp-sdk` owns the C-compatible host contract and source-compatible
  `App<N>` facade.
- `fpapp` owns ELF validation, packaging, inspection, verification, and the
  community-repository build pipeline.
- the Configurator owns local preview, transfer, slot management, documentation
  hooks, and catalogue refresh.

Layout and UI code do not know flash offsets or native entrypoint details.
Package tooling does not know how firmware schedules an instance.

## Firmware service compatibility

Host ABI v1 uses a size- and version-tagged `#[repr(C)]` `HostV1` table. All
channels exposed to an app are relative to its assigned layout span.

The host also supplies the app future's `RawWakerVTable`. Function pointers in
that table are linked at their real firmware addresses instead of being stored
as absolute link-time addresses inside the relocatable app image. The package
builder retains ELF relocation records for auditing and accepts only the
position-relative relocation kinds used by Thumb ROPI code; absolute or unknown
relocations fail the build.

| App facility | Host behavior in v1 |
| --- | --- |
| identity and layout | app ID, start channel, layout ID |
| faders | current values and independent change waiters |
| buttons and Shift | down, up, long press, current pressed state |
| clock | persistent subscription; 64-bit tick, start, stop, reset, division filtering |
| scenes | load and save events |
| parameters | load/save values, receive edits, answer value requests |
| app storage | default and per-scene FRAM records using existing addresses and postcard encoding |
| timers | monotonic millisecond delays; the host records the earliest requested deadline and sleeps until it instead of immediately repolling a pending timer |
| CV input/output | 0-10 V, 0-5 V, and bipolar jack modes and values |
| gates | configure level, set high, set low |
| LEDs | top/bottom/button and all current `LedMode` variants |
| MIDI output | CC/NRPN, note on, and note off through existing USB/DIN routing |
| MIDI input | USB/DIN selection, channel filtering, all channel messages, and NRPN |
| I2C | relative-channel fader values through the existing leader publisher |
| random | RP2350 ring-oscillator random values |
| quantizer | live global key and tonic, hysteretic pitch conversion, bypass and `Key::Off` behavior |
| global settings | swing and fader takeover mode |
| app helpers | `Global`, `Arr`, and analog latch behavior |

Each app future has at most 8 KiB of aligned instance storage. Firmware owns a
64-event ring and a 32-command queue per running instance. Independent
`EventReader` cursors let concurrent fader, button, clock, scene, parameter,
and MIDI tasks observe the same event instead of stealing it from one another.
If an app falls more than 64 relevant events behind, the oldest events are
discarded, matching the bounded nature of the firmware pub/sub paths.

The runtime owns up to 16 Embassy task instances, matching Faderpunk's 16
layout channels. App completion, initialization failure, exit, or layout
replacement drops the future, drains pending service cleanup, and returns all
owned jacks to high impedance.

## Flash allocation and transaction

```text
0x1000_0000 .. 0x1018_0000  firmware image       1536 KiB
0x1018_0000 .. 0x1020_0000  FPApp region          512 KiB
```

The firmware linker is restricted to the first 1536 KiB, so a normal firmware
image cannot overlap package storage.

Installation is intentionally one-way and recoverable:

1. Reject an invalid slot, zero length, oversize package, or busy installer.
2. If the installed app is active, stop every layout instance and wait for the
   layout manager to acknowledge that its task has exited and released its
   hardware. Persist the cleared layout and remember the stopped instances.
3. Erase the chosen control sector first, making the slot empty.
4. Erase enough package sectors for the declared length.
5. Accept strictly sequential chunks of at most 256 bytes.
6. Reparse the complete package directly from mapped flash.
7. Validate container, CRC, manifest, native envelope, entrypoint offsets,
   ABI compatibility (major equal, app minor no higher than the firmware's),
   duplicate app ID, and the 8 KiB runtime-state bound. A package that cannot
   launch never enters the catalogue.
8. Write the CRC-protected control record last and refresh the catalogue.
9. If the committed app ID matches the replaced app in the same slot, restore
   its instances to the layout (same channels and layout IDs, skipping any that
   no longer fit), persist it, and respawn them.

A reset during steps 3-7 exposes an empty slot after reboot. No partial package
is considered installed. Removing an app erases only its control sector.

## Runaway apps: watchdog and quarantine

An app's `poll()` runs synchronously on Core 1, so one that never returns
stalls the whole core. The hardware watchdog is the backstop:

- It is armed only on a unit that has at least one runnable FPApp (installed
  and not quarantined), with an 8 s timeout that Core 1 feeds every second.
  Units that never install an FPApp behave exactly as before and stay flashable
  over SWD.
- Around every call into app code, firmware records the slot in the watchdog
  `scratch0` register, which survives the reset, and clears it on return.
- If the watchdog fires while a slot is recorded, the next boot reads the
  marker, persists that slot as **quarantined**, and does not spawn it. A
  power-on or any reset without a marker quarantines nothing.
- A quarantined app stays installed and visible, and the slot list reports it
  as quarantined so the player can see which app hung the device. Changing the
  slot's contents (install, replace, or remove) lifts the quarantine.

This recovers from a hang; it does not pre-empt an app, contain a fault, or
limit what an app can do with the firmware privilege it runs at.

## `.fpapp` container v0

All fixed-width integers are unsigned little-endian. Section offsets are from
the first package byte and are four-byte aligned.

### Fixed header

| Offset | Size | Field |
| ---: | ---: | --- |
| 0 | 8 | magic `FPAPP\0\r\n` |
| 8 | 2 | container version (`0`) |
| 10 | 2 | runtime ABI version (`1`) |
| 12 | 4 | total package length |
| 16 | 2 | section count, at most 16 |
| 18 | 2 | header plus section-table length |
| 20 | 4 | CRC32 of all bytes after the section table |

Each 12-byte descriptor is `kind: u16`, `flags: u16`, `offset: u32`, and
`length: u32`. Flag bit zero means required. Sections may not overlap the table
or one another. Unknown optional sections are skipped; unknown required
sections reject the package.

| Kind | Required | Contents |
| ---: | :---: | --- |
| 1 | yes | CBOR manifest |
| 2 | yes | native program envelope and image |
| 3 | no | UTF-8 manual document; community packages use `faderpunk-manual-v1` JSON |
| 4 | no | UTF-8 Markdown setup notes |
| 5 | no | UTF-8 JSON Configurator metadata/settings hook |
| 6 | no | opaque signing metadata reserved for future policy |

### Manifest

The CBOR map has integer keys so firmware can parse it without allocation.

| Key | Field | Constraint |
| ---: | --- | --- |
| 0 | app ID | `100..=255` |
| 1 | version | three `u16` values |
| 2 | program kind | `1` for Thumb position-independent code (`ropi-rwpi`) |
| 3 | name | UTF-8, 1-32 bytes |
| 4 | description | UTF-8, 1-96 bytes |
| 5 | author | UTF-8, 1-64 bytes |
| 6 | channels | `1..=16` |
| 7 | display color | 24-bit RGB in `u32` |
| 8 | icon | Faderpunk icon discriminant |
| 9 | parameter count placeholders | an array of CBOR `null` values, at most `APP_MAX_PARAMS`; parameter definitions live in section 5 |
| 10 | requested persistent bytes | reserved for policy/inspection |
| 11 | execution units per event | reserved for future policy |
| 12 | capability bitmap | reserved for declaration/display policy |
| 13 | firmware identity | exactly 32 bytes; build provenance only, not a compatibility gate |
| 14 | ABI major | `u16`; must equal the firmware's `FPAPP_ABI_MAJOR` (absent reads as `0`) |
| 15 | ABI minor | `u16`; must not exceed the firmware's `FPAPP_ABI_MINOR` (absent reads as `0`) |
| 16 | zero-initialised RW bytes | `u32`; `.bss` under `ropi-rwpi`; firmware refuses more than 256 bytes at spawn (absent reads as `0`) |

Firmware repeats builder validation and never trusts browser-side parsing.

### Native envelope

The program section starts with a 28-byte `FPN0` envelope:

| Offset | Size | Field |
| ---: | ---: | --- |
| 0 | 4 | magic `FPN0` |
| 4 | 2 | envelope version (`0`) |
| 6 | 2 | header length (`28`) |
| 8 | 4 | `fpapp_required_bytes` image offset |
| 12 | 4 | `fpapp_init` image offset |
| 16 | 4 | `fpapp_poll` image offset |
| 20 | 4 | `fpapp_drop` image offset |
| 24 | 4 | native image length |

The image is linked at address zero using the `ropi-rwpi` relocation model:
code and read-only data are position-independent, and writable statics are
addressed relative to a static-base register (r9) that firmware points at a
per-instance RAM block before entering app code. Only zero-initialised data is
supported (`.bss`, manifest key 16). The builder rejects a non-empty `.data`,
any other allocated writable section, unresolved relocations, missing exports,
and entrypoints outside the image. Firmware adds
the installed XIP base and Thumb bit only after validation.

## Installation protocol

The existing 512-byte Configurator transport appends these request variants:

- `GetFpAppSupport`;
- `GetFpAppSlots`;
- `BeginFpAppInstall { slot, total_len }`;
- `WriteFpAppChunk { offset, len, data }`;
- `CommitFpAppInstall`;
- `AbortFpAppInstall`;
- `RemoveFpApp { slot }`;
- `ReadFpAppSection { slot, section, offset }`.

Support reports the firmware identity (provenance), the ABI major and minor,
the slot count, package maximum, and chunk size. Chunk messages and section responses have serialization tests proving
they remain within the transport limit. Queries are kept sequential in the
Configurator because a MIDI device supports one in-flight response receiver.

## Configurator integration

The Apps page:

- shows the normal grouped app catalogue first;
- shows a compact **Installed Apps** section at the bottom;
- displays the device's numbered slots (eight, as reported by support) with
  Install/Replace/Remove actions and a quarantined indicator;
- parses magic, versions, section ranges, CRC, manifest, and native envelope
  locally before transfer;
- checks ABI compatibility against the device's reported major and minor before
  enabling Install;
- shows setup notes and requires one trust confirmation;
- shows transfer progress and aborts a failed transaction when possible;
- reads Manual, Setup, and Settings sections back from the device;
- merges installed app color, icon, and real `CONFIG` parameters into the
  normal catalogue, so the layout editor uses the same controls as built-ins;
- renders structured installed manuals through the same `ManualApp` component
  as built-ins, including the icon, app color, parameter/state lists, channel
  diagrams, typography, spacing, and setup disclosure;
- shows settings in the normal active-app parameter panel; the slot table
  remains limited to Install/Replace/Remove;
- refreshes both slots and catalogue after install or removal.

`faderpunk-manual-v1` wraps the existing community `manual-tab.json` entry
without flattening it. That entry deliberately has the same data shape as the
Configurator's built-in `ManualAppData`, with Markdown strings in place of
React nodes. Older development packages containing plain Markdown remain
readable through a compatibility fallback.

An app can show a parameter only while another is in a given state by
declaring it with `add_param_if` in its `CONFIG`, exactly as built-in apps do.
The builder then adds an optional `showIf` list to the document's `app` object,
parallel to `params`: one entry per parameter, `null` when it is always shown,
otherwise `{ "param": <index of the controlling param>, "mask": <bit n set =
shown while its value is n> }`. This is a display hint for the Configurator
only: firmware stores the Settings section as opaque text, a hidden parameter
keeps its value and is saved like any other, and no ABI change is involved. The
key is omitted for apps with no conditional parameters, so existing apps and
packages are unchanged, and a Configurator that does not know `showIf` simply
shows every parameter. A malformed `showIf` is ignored as a whole.

The Settings document describes parameter controls, not their current or
default values. This matches built-in apps: defaults remain in the app's Rust
`ParamStore` constructor, which the community source transformation preserves
unchanged. On first spawn, an empty or app-ID-mismatched FRAM record leaves
those defaults intact. `GetAppParams` then reads the live values from the
running app, and subsequent edits are saved with the same layout-ID and app-ID
guards used by built-ins.

### Configurator screenshots

These screenshots are from the live hardware acceptance session. Installed
apps join the normal catalogue and documentation rather than creating a
second, parallel user interface.

![Sift in the normal two-channel app catalogue](images/fpapp/apps-catalog.jpg)

![Sift installed in slot 1](images/fpapp/installed-apps.jpg)

![Sift manual rendered with the normal app-manual layout](images/fpapp/sift-manual.jpg)

The UI avoids exposing flash sizes, ABI hashes, native envelope details, or
transaction internals in normal help text. A mismatch is presented as the
actionable sentence “This app needs a different firmware version.”

## Author and community build workflow

Build all apps in `faderpunk-community-apps` against a clean Faderpunk checkout:

```sh
make fpapps FADERPUNK_DIR=/path/to/faderpunk
```

The repository Make target runs:

```text
fpapp build-community --repo COMMUNITY --output COMMUNITY/build/fpapps \
  --firmware-revision FADERPUNK_GIT_REVISION
```

For each catalog entry, the builder:

1. reads `apps/<module>.rs`, `apps-catalog.json`, and `manual-tab.json`;
2. generates and runs a metadata helper to serialize the app's exact `CONFIG`
   parameter definitions;
3. rewrites only the static task shell and compiles the original app logic as
   `no_std` Thumb ROPI code;
4. rejects writable allocated sections and absolute or unknown relocations;
5. packages code, identity, author, channel count, the lossless structured
   manual, setup notes, icon, color, and parameters;
6. writes one kebab-case `.fpapp` per app to the output directory.

`fpapp inspect` prints package metadata and resource requirements. `fpapp
verify` reparses the artifact and can require an expected firmware identity.
Generated packages are artifacts; reviewed Rust and JSON remain source of
truth.

## Verification status

Automated evidence includes:

- golden container build/parse tests, optional hooks, CRC, bounds, overlap,
  duplicate section, unknown required section, and native envelope checks;
- firmware identity parsing, and the ABI compatibility rule (newer firmware
  accepts older apps; older firmware and a different major are refused);
- fixed-slot tests for interrupted install, reopen, sequential chunks,
  replacement, removal, duplicate IDs, store-level active-app protection, and
  size limits;
- host-driven async future initialization, polling, drop, and state retention;
- independent event-reader fanout so concurrent app tasks do not steal events;
- persistent clock subscription and 64-bit tick regression coverage;
- live quantizer scale/tonic regression coverage;
- MIDI input source and channel filtering regression coverage;
- Configurator lint and production TypeScript/Vite build;
- cross-compilation of firmware and all current community apps;
- package verification for Heat Pump, Grooves, and Sift.

At the time of the first hardware acceptance, the release link used 1,014,388
bytes of the 1,572,864-byte firmware flash partition and 419,480 bytes of
524,288 bytes of static RAM. A release link of `origin/main` at `4e464269`
(before v1.13) uses about 1,016,972 bytes of flash (555,892 free) and 458,764
bytes of static RAM (65,524 free). Most of the growth is the Embassy task
arena, now 384 KiB (`task-arena-size-393216`), partly funded by shrinking the
Core 1 stack to 32 KiB. Active FPApp futures allocate their bounded instance state from that
arena.

Physical-device acceptance was completed on 2026-08-28 against feature commit
`82d03d08e2d88ed7d7334bf558259e709ba04754`, with firmware identity
`82d03d08e2d88ed7d7334bf558259e709ba04754655f1e5ff36f1928493e10b1`.
The flashed UF2 had SHA-256
`a0067fa8265629b8839544341d4759cdbd657d4357ad080b5ede4ca954577ee6`.
The matching packages had these SHA-256 values:

- Grooves: `f061ff020eb9aac2b4a8cec4d9f8b8969b456598740e17861f6d6adf0eae7ade`;
- Heat Pump: `b99508f8ab97c5c2971e670440653b8f301edf5fe14b511101fad67edeb0565a`;
- Sift: `3120b52d5dd6d2234681dcc350c373889b00374ef64f23fa21f2e57c7af14142`.

The device rebooted and enumerated after flashing, and the exact-match verifier
accepted all three packages before upload. Sift, Grooves, and Heat Pump were
installed independently, added to layouts, configured through the normal
settings controls, and read through the normal Manual page. Install, replace,
remove, and Clear All Apps were repeated with active apps. Replacement and
removal automatically cleared the affected layout entries, stopped output,
and left the LEDs dark instead of asking the player to edit the layout first.
The device remained responsive after Grooves and Heat Pump started their 1 ms
timer loops, and the same layout and app metadata were re-read successfully
after a full Configurator reload. The final photographed state has Sift
installed in slot 1.

That run exposed and fixed two hardware-only failures: a package-local
`RawWakerVTable` containing absolute function addresses, and an immediate wake
signal that turned scheduled delays into a USB-starving repoll loop. The host
now owns the waker table, the builder rejects absolute or unknown relocations,
and timer requests retain only the earliest deadline without signalling the
currently polling task. External CV, clock, MIDI, and I2C timing stress remains
useful release validation; it is separate from the completed install,
enumeration, configuration, timer, and reconnect acceptance pass.

The final code-review pass after that flash replaced the native-task grace
delay with an explicit completion acknowledgement, rejects over-budget runtime
state before publishing a slot, validates the complete native envelope in the
Configurator, and made event cursors wrap-aware. These changes tighten the
same tested boundaries; they do not alter the app-facing ABI.

## Risks and follow-up decisions

Maintainers should keep evaluating these:

1. **Trusted native code.** A reviewed community build/signing policy is the
   main security control. Native faults are not contained; only a hang is
   recovered, by the watchdog.
2. **Firmware updates.** Package flash is preserved, but incompatible slots are
   ignored until rebuilt/reinstalled. The Configurator should keep making this
   easy; it should not silently run stale code.
3. **Cooperative scheduling.** The existing community review rule against busy
   loops remains essential. The watchdog quarantines an app whose call never
   returns; an app that is merely slow, or busy-loops but still returns inside
   the 8 s timeout, is not detected.
4. **Bounded queues.** Event and command overflow policy is explicit, but
   worst-case mixed-layout latency and jitter should be measured on hardware.
5. **Signatures.** The container reserves signing metadata; publisher identity,
   curated CI, revocation, and on-device enforcement are separate policy work.
6. **Compatibility surface.** Additive host changes bump the ABI minor and
   stay compatible with installed apps; incompatible host-table or behavioral
   changes require a new ABI major and rebuilt packages. A change to what an
   existing host function does adds no new constant, so nothing in the build
   flags it and it needs a deliberate bump. Capability negotiation may be
   useful once more than one firmware generation needs support.

## Acceptance recommendation (historical)

Accepted and merged as #666; the recommendation below is kept as the record.

The real-device Configurator/runtime acceptance gate has passed for all three
current community apps, and the clean release build reports acceptable
flash/RAM headroom. Treat ABI 1 as experimental until external-signal timing and
mixed-layout soak testing establish release margins. If accepted, land
firmware/runtime/tooling and Configurator together so the UI never advertises
an unavailable protocol. Then update community CI to publish `.fpapp` artifacts
from reviewed source for each compatible firmware release.

The central product test is simple: after the one-time firmware update, a
player can try Heat Pump, Grooves, Sift, and future community apps from the Apps
page without entering BOOTSEL or replacing firmware again.
