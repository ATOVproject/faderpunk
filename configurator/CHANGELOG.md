# Changelog

## 1.14.0 (2026-12-21)

### Features

- AD Envelope — separate MIDI In and MIDI Out channels (#724)
- Configurator — hide params that don't apply to the current mode (#725)
- add ADSR 3ch and ADSR 4ch apps, moved from the community apps (#751)
- Aux jacks — add a Run gate out mode that is high while the clock is running (#760)
- Scenes — save and recall scale/tonic and tempo/swing (#763)
- Auto clock source (Aux > USB > DIN > Internal) (#762)
- Analog clock source, Clock in and Reset in Aux modes, Run gate in mode (#767)

### Fixes

- Manual — list Scene before Shift, matching the panel (#744)
- libfp + firmware — satisfy rustfmt/clippy from Rust 1.100.1 (#747)
- Turing+ — clock input stays at 0-10V regardless of the Range setting (#750)
- Clock apps — LEDs turn off when the clock stops (#748)
- MIDI to CV — Velocity restores on unmute, Velocity on Gate follows velocity (#749)
- Reset out — consistent 2 ms lead before the first clock out on MIDI Start, and the Run gate rises with the reset pulse (#761)
- ADSR 3ch/4ch — gate time off by default with a finer curve, optional retrigger (#766)

## 1.14.0-beta.0 (2026-12-21)

### Features

- AD Envelope — separate MIDI In and MIDI Out channels (#724)
- Configurator — hide params that don't apply to the current mode (#725)
- add ADSR 3ch and ADSR 4ch apps, moved from the community apps (#751)
- Aux jacks — add a Run gate out mode that is high while the clock is running (#760)
- Scenes — save and recall scale/tonic and tempo/swing (#763)
- Auto clock source (Aux > USB > DIN > Internal) (#762)
- Analog clock source, Clock in and Reset in Aux modes, Run gate in mode (#767)

### Fixes

- Manual — list Scene before Shift, matching the panel (#744)
- libfp + firmware — satisfy rustfmt/clippy from Rust 1.100.1 (#747)
- Turing+ — clock input stays at 0-10V regardless of the Range setting (#750)
- Clock apps — LEDs turn off when the clock stops (#748)
- MIDI to CV — Velocity restores on unmute, Velocity on Gate follows velocity (#749)
- Reset out — consistent 2 ms lead before the first clock out on MIDI Start, and the Run gate rises with the reset pulse (#761)
- ADSR 3ch/4ch — gate time off by default with a finer curve, optional retrigger (#766)

## 1.13.0 (2026-11-09)

### Features

- add installable native community apps (#666)
- surface community apps in the configurator (#664)
- build the remaining community apps as installable fpapps (#677)
- resolve libfp lookup tables through the host (#686)
- raise installable app slots from four to eight (#687)
- resolve custom V/Oct curves in installed apps (#689)
- let apps mark their params changed for the configurator to poll
- community app manuals, catalogue embed and versioned packages (#695)
- sticky settings save bar, save buttons green when in sync (#698)
- open recall pop-up as soon as a setup file is chosen (#699)
- sticky tab bar (#700)
- Configurator — back-to-top button (#721)
- Configurator — Community tab (#722)

### Fixes

- recognize FPApp tooling in scope checks (#665)
- announce only the apps that answered in the param batch (#690)
- guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree
- Automator reports its NRPN param as bool instead of MidiNrpn (#710)
- fetch params for apps added after clearing the layout (#712)
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- Apps tab — add a gap between the app lists and Installed Apps (#717)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)
- Configurator — Device tab crash on apps with enum parameters (#720)
- Configurator — bump react-router and vite for security advisories
- FPApp — replacing an installed app in its slot keeps it in the layout (#740)
- Manual — fill documentation gaps found in audit (#735)

## 1.13.0-beta.2 (2026-10-25)

### Features

- add installable native community apps (#666)
- surface community apps in the configurator (#664)
- build the remaining community apps as installable fpapps (#677)
- resolve libfp lookup tables through the host (#686)
- raise installable app slots from four to eight (#687)
- resolve custom V/Oct curves in installed apps (#689)
- let apps mark their params changed for the configurator to poll
- community app manuals, catalogue embed and versioned packages (#695)
- sticky settings save bar, save buttons green when in sync (#698)
- open recall pop-up as soon as a setup file is chosen (#699)
- sticky tab bar (#700)
- Configurator — back-to-top button (#721)
- Configurator — Community tab (#722)

### Fixes

- recognize FPApp tooling in scope checks (#665)
- announce only the apps that answered in the param batch (#690)
- guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree
- Automator reports its NRPN param as bool instead of MidiNrpn (#710)
- fetch params for apps added after clearing the layout (#712)
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- Apps tab — add a gap between the app lists and Installed Apps (#717)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)
- Configurator — Device tab crash on apps with enum parameters (#720)

## 1.13.0-beta.1 (2026-10-16)

### Features

- add installable native community apps (#666)
- surface community apps in the configurator (#664)
- build the remaining community apps as installable fpapps (#677)
- resolve libfp lookup tables through the host (#686)
- raise installable app slots from four to eight (#687)
- resolve custom V/Oct curves in installed apps (#689)
- let apps mark their params changed for the configurator to poll
- community app manuals, catalogue embed and versioned packages (#695)
- sticky settings save bar, save buttons green when in sync (#698)
- open recall pop-up as soon as a setup file is chosen (#699)
- sticky tab bar (#700)

### Fixes

- recognize FPApp tooling in scope checks (#665)
- announce only the apps that answered in the param batch (#690)
- guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree
- Automator reports its NRPN param as bool instead of MidiNrpn (#710)
- fetch params for apps added after clearing the layout (#712)
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- Apps tab — add a gap between the app lists and Installed Apps (#717)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)

## 1.13.0-beta.0 (2026-09-29)

### Features

- add installable native community apps (#666)
- surface community apps in the configurator (#664)
- build the remaining community apps as installable fpapps (#677)
- Firmware: resolve libfp lookup tables through the host (#686)
- raise installable app slots from four to eight (#687)
- Firmware: resolve custom V/Oct curves in installed apps (#689)
- let apps mark their params changed for the configurator to poll
- community app manuals, catalogue embed and versioned packages (#695)
- sticky settings save bar, save buttons green when in sync (#698)
- open recall pop-up as soon as a setup file is chosen (#699)
- sticky tab bar (#700)

### Fixes

- recognize FPApp tooling in scope checks (#665)
- Firmware: announce only the apps that answered in the param batch (#690)
- guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- fpapp-sdk: mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree

## 1.12.0 (2026-09-01)

### Features

- variable PPQN external clock input and phase-correct clock ticks (#579)
- Curve::Deadzone fader curve + wire into 8 apps (#578)
- add automated PR scope-check policy (informational only) (#654)

### Fixes

- reject non-ASCII app names and descriptions (#601)
- support current Rust toolchains (#632)
- align .text section start to 8 bytes (#614)
- never block the clock gatekeeper on a full pubsub (#636)
- keep the metronome off the clock pubsub (#638)
- drop unconsumed docs/apps manual-entry format from PR scope policy (#657)
- turing mute ignores gate/MIDI outputs (#668)

## 1.12.0-beta.1 (2026-08-25)

### Features

- variable PPQN external clock input and phase-correct clock ticks (#579)
- Curve::Deadzone fader curve + wire into 8 apps (#578)
- add automated PR scope-check policy (informational only) (#654)

### Fixes

- reject non-ASCII app names and descriptions (#601)
- support current Rust toolchains (#632)
- align .text section start to 8 bytes (#614)
- never block the clock gatekeeper on a full pubsub (#636)
- keep the metronome off the clock pubsub (#638)
- drop unconsumed docs/apps manual-entry format from PR scope policy (#657)

## 1.12.0-beta.0 (2026-08-07)

### Features

- variable PPQN external clock input and phase-correct clock ticks (#579)
- Curve::Deadzone fader curve + wire into 8 apps (#578)
- automated gain calibration wizard with AUX frequency measurement (#574)

## 1.11.0 (2026-08-05)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)
- add generated, embeddable apps index page (#600)

### Fixes

- consolidate troubleshooting docs, drop stale WebUSB copy (#595)
- auto-generate simulator app catalog from apps source (#597)

## 1.11.0-beta.1 (2026-08-03)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)
- add generated, embeddable apps index page (#600)

### Fixes

- consolidate troubleshooting docs, drop stale WebUSB copy (#595)
- auto-generate simulator app catalog from apps source (#597)

## 1.11.0-beta.0 (2026-07-11)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)

## 1.10.1 (2026-07-10)

### Fixes

- [rnd,rnd_plus] restore last color on unmute and fix mute toggling (#585)

## 1.10.0 (2026-07-06)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)
- simulator mode for offline use (#535)

### Fixes

- don't auto-connect on device-less routes (#545)
- recall setup in configurator (#547)
- load params for duplicated apps so they appear in Active Apps (#558)

## 1.10.0-beta.1 (2026-06-23)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)
- simulator mode for offline use (#535)

### Fixes

- don't auto-connect on device-less routes (#545)
- recall setup in configurator (#547)
- load params for duplicated apps so they appear in Active Apps (#558)

## 1.10.0-beta.0 (2026-06-12)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)
- simulator mode for offline use (#535)

### Fixes

- don't auto-connect on device-less routes (#545)
- recall setup in configurator (#547)

## 1.9.0 (2026-05-04)

### Features

- show led info on scene button press (#489)
- add random+ app (#453)
- add clock divider+ app  (#456)
- add fp-grids app (#467)
- add swing option to clock (#491)
- per-note midi channels for fp-grids (#512)

### Fixes

- add NRPN param to app manuals (#496)
- rename Bipolar param to Range (#501)
- some QoL fixes (#504)
- clippy issues

## 1.9.0-beta.0 (2026-04-17)

### Features

- show led info on scene button press (#489)
- add random+ app (#453)
- add clock divider+ app  (#456)
- add fp-grids app (#467)
- add swing option to clock (#491)

### Fixes

- add NRPN param to app manuals (#496)
- rename Bipolar param to Range (#501)
- some QoL fixes (#504)

## 1.8.5 (2026-03-16)

### Fixes

- get the actual latest firmware version

## 1.8.4 (2026-03-15)

### Fixes

- add markdown parser for app entries (#451)

## 1.8.3 (2026-02-24)

### Fixes

- update url (#445)

## 1.8.2 (2026-02-24)

### Fixes

- use react landing page (#443)

## 1.8.1 (2026-02-24)

### Fixes

- check faderpunk version on landing page (#440)

## 1.8.0 (2026-02-23)

### Features

- add jump and scale latch pickup modes
- add takeover modes to manual (#437)

## 1.8.0-beta.0 (2026-02-11)

### Features

- add jump and scale latch pickup modes

## 1.7.1 (2026-02-08)


### Bug Fixes

* remove unused navigate parameter from connect function ([73daa2a](https://github.com/ATOVproject/faderpunk/commit/73daa2a6706150434c5fbfcb7e88f0e818e32dcb))

## 1.7.0 (2026-02-08)


### Features

* **ad:** add MIDI retrigger param ([9586ddd](https://github.com/ATOVproject/faderpunk/commit/9586ddd1744a2f9c979d33b4b157aa40a37fe25f))
* add specialized midi params ([b288f57](https://github.com/ATOVproject/faderpunk/commit/b288f5720255efaf136464408599725ac0be9adf))
* **lfo_plus:** add lfo+ app ([70c0e08](https://github.com/ATOVproject/faderpunk/commit/70c0e08db9191077978210b2bdf3aabb5b56704a))
* **lfo+:** add reset cv destination ([#415](https://github.com/ATOVproject/faderpunk/issues/415)) ([999b274](https://github.com/ATOVproject/faderpunk/commit/999b2748e2dd3df546b598cd3d94e1e65df267d2))
* **midi2cv:** add velocity to gate param ([6cc69d0](https://github.com/ATOVproject/faderpunk/commit/6cc69d0b96ea2656e40b04266c9a5b510db5e5b2))
* **midi:** add documentation for v1.7 midi functions ([#416](https://github.com/ATOVproject/faderpunk/issues/416)) ([1dd560d](https://github.com/ATOVproject/faderpunk/commit/1dd560d0ab02e2641c838b147e2b2227df6cb62c))
* **midi:** midi out routing ([9d773b1](https://github.com/ATOVproject/faderpunk/commit/9d773b1806c5dbd52df542d4363190df5460756f))


### Bug Fixes

* **configurator:** enable linting in CI ([59c8de5](https://github.com/ATOVproject/faderpunk/commit/59c8de550a44facd3de89ac20955cbb66cc86f50))
* **led:** increase dynamic range, simplify nomenclature ([0e31ec7](https://github.com/ATOVproject/faderpunk/commit/0e31ec763b87c831eba9ef241cc8ba6850e71987))
* **manual:** configurator link ([#403](https://github.com/ATOVproject/faderpunk/issues/403)) ([d2779c6](https://github.com/ATOVproject/faderpunk/commit/d2779c656713263850fe4f247e6e3b06303667b8))
* **manual:** more typo corrections ([3209bfd](https://github.com/ATOVproject/faderpunk/commit/3209bfd035e2a50a936985298a729cd01d1278e7))

## 1.6.4 (2026-02-04)


### Bug Fixes

* **configurator:** make landing page look like before ([9404302](https://github.com/ATOVproject/faderpunk/commit/9404302907d999a0e8a729f44f43924306cc30ce))
* **configurator:** redirect all hash links to the correct version ([a6169ed](https://github.com/ATOVproject/faderpunk/commit/a6169ede4b2466f889c5aca0cb1a64cc8bdf5934))
* **configurator:** try to autoconnect when coming from landing page ([98b76d4](https://github.com/ATOVproject/faderpunk/commit/98b76d4e9afef4913d741e5a664e8f0f805b3662))

## 1.6.3 (2026-02-03)


### Bug Fixes

* **configurator:** deploy configurator to versioned folders ([437f5df](https://github.com/ATOVproject/faderpunk/commit/437f5df7909c895f7e41b0318b20dc0b6eedc2a1))

## 1.6.2 (2026-01-25)


### Bug Fixes

* add hardware factory reset ([e3fef02](https://github.com/ATOVproject/faderpunk/commit/e3fef022b1dbe497aed6c3875c32e3c481ca1297))
* **configurator:** add browser connection troubleshooting ([58ebc41](https://github.com/ATOVproject/faderpunk/commit/58ebc4159a38061d8460988dea654dcf277dabbb))
* **configurator:** auto-inject firmware version from release-please manifest ([a1adab9](https://github.com/ATOVproject/faderpunk/commit/a1adab94a3a345d6ee35c38055bf28099ec521d9))

## 1.6.1 (2025-12-08)


### Bug Fixes

* **configurator:** properly redirect for firmware update ([87e3dca](https://github.com/ATOVproject/faderpunk/commit/87e3dca452617e5296701fc86dab27eac9ff1003))

## 1.6.0 (2025-12-07)


### Features

* add beta release workflow for develop branch ([a2b53e5](https://github.com/ATOVproject/faderpunk/commit/a2b53e527aa9b3a8ad26e31ac545ffcb56c35ca9))
* add possibility to save and recall app layouts & params ([e724ac0](https://github.com/ATOVproject/faderpunk/commit/e724ac087893a3beb53ea4e4f39449dbb238ea68))
* bump minimum version to 1.5.0 ([fac1741](https://github.com/ATOVproject/faderpunk/commit/fac17412d1c5de3a39e96a868c9d4d54458fc7d7))
* **clock_div:** add clock divider app ([8214a38](https://github.com/ATOVproject/faderpunk/commit/8214a381734eb4eae5093b052888349c3a432995))
* **configurator:** add factory reset function ([85dc047](https://github.com/ATOVproject/faderpunk/commit/85dc047d3a8b463a746925df9de9c8778841c739))
* **configurator:** add Key and Tonic mapping to the manual ([feeecf0](https://github.com/ATOVproject/faderpunk/commit/feeecf0016221613179044eb81c7932c2f2e023a))
* **configurator:** store config with layout in setup file ([0d4fd4e](https://github.com/ATOVproject/faderpunk/commit/0d4fd4e4bc4791298987e24f4747662a824a0d8c))
* **manual:** update Turing and Turing+ manual ([a1d8c46](https://github.com/ATOVproject/faderpunk/commit/a1d8c46e57b97d284cf7d8bc5a9bc542acf13a20))
* **midi2cv:** add velocity to `Gate` and `Note Gate` mode ([0d1af52](https://github.com/ATOVproject/faderpunk/commit/0d1af527f043444cdca86e41e00f9963fcdd0339))
* **panner:** add panner app ([d990c75](https://github.com/ATOVproject/faderpunk/commit/d990c752e5bdd51704a1323dfc798c50b7ba33e6))


### Bug Fixes

* **configurator:** consider BASE_URL for icons ([55ee6ab](https://github.com/ATOVproject/faderpunk/commit/55ee6ab32aebf80b36a8d7deaf5ab75384f794a8))
* **configurator:** fix recall of setup params ([0252d77](https://github.com/ATOVproject/faderpunk/commit/0252d77477f33db10f1f4892456ba36381ef4425))
* **configurator:** fix some copy to reflect save/recall setup ([f9c57ea](https://github.com/ATOVproject/faderpunk/commit/f9c57ea7a64198a8d8c79ffc31b666fd7821bb6d))
* **manual:** fix some typo ([e60559b](https://github.com/ATOVproject/faderpunk/commit/e60559b2d4f5d8340c32970aa2e97fb19135f43f))

## 1.5.4 (2025-11-08)


### Bug Fixes

* **configurator:** change description for deployment testing ([de51654](https://github.com/ATOVproject/faderpunk/commit/de51654d8173a59e2045abe8515c66ce270fc26d))

## 1.5.3 (2025-11-08)


### Bug Fixes

* **configurator:** add package description for beta testing ([0049628](https://github.com/ATOVproject/faderpunk/commit/0049628dd29c81bd76c4d90b02994de37bc52a26))

## 1.5.2 (2025-10-27)


### Bug Fixes

* **configurator:** add proper semver version check ([2d19880](https://github.com/ATOVproject/faderpunk/commit/2d19880aa5bc3b1ed0b55ea80fbd08fbf511c15a))

## 1.5.1 (2025-10-25)


### Bug Fixes

* **configurator:** disable configurator version check ([284994f](https://github.com/ATOVproject/faderpunk/commit/284994f1b60a743d03e1ddae28b4c40121c4c95f))

## 1.5.0 (2025-10-24)


### Features

* **manual:** update app manual for v1.4.0 ([aa4e1a8](https://github.com/ATOVproject/faderpunk/commit/aa4e1a8eb90faa8210cea510e0c37056666d29af))


### Bug Fixes

* **configurator:** use proper bool default value ([3655941](https://github.com/ATOVproject/faderpunk/commit/3655941bfef41835c5396c851e45e447f28b4030))

## 1.4.0 (2025-10-21)


### Features

* **configurator:** add button to clear apps ([0c0a009](https://github.com/ATOVproject/faderpunk/commit/0c0a009cf2f81465bafa899d1dc1f46d7f170aac))

## 1.3.2 (2025-10-15)


### Bug Fixes

* **configurator:** add troubleshooting link ([f8595a8](https://github.com/ATOVproject/faderpunk/commit/f8595a8c8c6eb68503c874d82b0fd2ccdcb51484))

## 1.3.1 (2025-10-14)


### Bug Fixes

* **manual:** add app parameters and storage to manual ([8d0e976](https://github.com/ATOVproject/faderpunk/commit/8d0e9764102711f85be2cd3df40cc2a23ed6e1cf))

## 1.3.0 (2025-10-10)


### Features

* **configurator:** add mvm ([6b5da0d](https://github.com/ATOVproject/faderpunk/commit/6b5da0dda5050dd381d745d9fe097c867a5eb4cd))


### Bug Fixes

* **configurator:** integrate manual into configurator ([421e8e0](https://github.com/ATOVproject/faderpunk/commit/421e8e0a20e9b916d4a7ee06aecf4bebfee9d224))
* **configurator:** show device version in settings tab ([f23d99a](https://github.com/ATOVproject/faderpunk/commit/f23d99ae27ab8d00903d625c0c01467e4f5bebf6))

## 1.2.3 (2025-10-10)


### Bug Fixes

* **configurator:** fix app links to manual ([d2667ba](https://github.com/ATOVproject/faderpunk/commit/d2667ba2be17f8ad061c3a959d8a2fe4981639bc))
* **configurator:** quick manual styling fixes ([f5064e7](https://github.com/ATOVproject/faderpunk/commit/f5064e79722c6b8c5b33f75d9a5ae550a976904d))

## 1.2.2 (2025-10-09)


### Bug Fixes

* **configurator:** fix routing for GitHub pages ([492e4e0](https://github.com/ATOVproject/faderpunk/commit/492e4e0fa7e15e6c9a06de207a7c1fafb273ea7b))

## 1.2.1 (2025-10-09)


### Bug Fixes

* **configurator:** lil update procedure fix ([57a4be6](https://github.com/ATOVproject/faderpunk/commit/57a4be60a0d82dd4e61fb84e94aeb927f3bdfc94))

## 1.2.0 (2025-10-09)


### Features

* **configurator:** add initial version of all app manuals ([97b56ac](https://github.com/ATOVproject/faderpunk/commit/97b56ac8cc710de155e91d75991c91e817336086))
* **configurator:** add manual page ([85385e0](https://github.com/ATOVproject/faderpunk/commit/85385e0b8e120beb1da348b64f72b74a90878daf))
* **configurator:** add manual template ([7085070](https://github.com/ATOVproject/faderpunk/commit/7085070a91ee656017a0609ef877c792688835ba))
* **configurator:** add update guide and fw link ([d7107ef](https://github.com/ATOVproject/faderpunk/commit/d7107ef0bc6f471b7db07487f801f2b8fd98ba2f))
* **configurator:** display update message ([7d9894f](https://github.com/ATOVproject/faderpunk/commit/7d9894f1a00586aadf572688de869befd9213318))
* **configurator:** manual app style improvements ([e49bde3](https://github.com/ATOVproject/faderpunk/commit/e49bde3ae6fc3673980b923e082d92b676ba0104))


### Bug Fixes

* **configurator:** add app params to manual ([155e9dd](https://github.com/ATOVproject/faderpunk/commit/155e9dd28b5538a9c38c537d81168a478c6c8c3e))
* **configurator:** add favicon ([86f45d4](https://github.com/ATOVproject/faderpunk/commit/86f45d4a64771430ea2af9c43db3ed65ae9378e0))

## 1.1.1 (2025-10-08)


### Bug Fixes

* **configurator:** disambiguate range names ([87947ef](https://github.com/ATOVproject/faderpunk/commit/87947eff463d2df42dd188c7e4e625f18bbcfc08))
* **configurator:** properly parse enum defaultValue ([00db2a0](https://github.com/ATOVproject/faderpunk/commit/00db2a0a3bf569ce80076519ba075b3a451232b6))

## 1.1.0 (2025-09-25)


### Features

* **configurator:** rename params, fix float field ([9349aa6](https://github.com/ATOVproject/faderpunk/commit/9349aa624432e3aef66b71a7a1a19e2b40dacef8))


### Bug Fixes

* **clock:** limit extra reset sources ([7fc8619](https://github.com/ATOVproject/faderpunk/commit/7fc861910648376d5f7963214c1c6f2a33df7bd5))
* **configurator:** add about tab and attributions ([8d9ab89](https://github.com/ATOVproject/faderpunk/commit/8d9ab8931922e0896094a5cd518bd5de71b207ca))

## 1.0.0 (2025-09-20)


### ⚠ BREAKING CHANGES

* **configurator:** release configurator 1.0

### Features

* **configurator:** connect page, minor additions ([1cdc8fa](https://github.com/ATOVproject/faderpunk/commit/1cdc8fa2aa7c5317e34098bbccf467846a3ef4a7))
* **configurator:** release configurator 1.0 ([92e3091](https://github.com/ATOVproject/faderpunk/commit/92e30914e5ff6fb1166a851732133617dbcc89ac))
* **configurator:** remove old configurator ([b7a6e8d](https://github.com/ATOVproject/faderpunk/commit/b7a6e8dbf9178e843c263c4dd770563a45285b53))
* **configurator:** save global settings ([f4327d5](https://github.com/ATOVproject/faderpunk/commit/f4327d5cf02dc863f2a128905cf3f416ac6e40ce))


### Bug Fixes

* **configurator:** disable popover when dragging in layout ([63dc2ba](https://github.com/ATOVproject/faderpunk/commit/63dc2bae4d2ace8bd0af23505d5678ba0ef9c79e))
* **configurator:** properly check activeId against null ([90fb701](https://github.com/ATOVproject/faderpunk/commit/90fb701aa63a5194b88faac822afe6193f6b051a))

## 0.2.1 (2025-08-21)


### Bug Fixes

* **configurator:** fix color param not being sent ([9ba5bc9](https://github.com/ATOVproject/faderpunk/commit/9ba5bc90c3f8f7cfe6ddf721e7f45ae085234d3e))

## 0.2.0 (2025-08-21)


### Features

* add and set params for apps ([55317b9](https://github.com/ATOVproject/faderpunk/commit/55317b90ed6b0cb6c315737603fbe55b6cc37220))
* add HeroUI based suuuuper basic configurator ([6c9d8f8](https://github.com/ATOVproject/faderpunk/commit/6c9d8f883761ea245638a462122535bff55e4091))
* add postcard encoded app config list ([e8889cd](https://github.com/ATOVproject/faderpunk/commit/e8889cdf681f7d432e7dd9eb648a76410ab0928d))
* **config:** retrieve app state from configurator ([1b9d105](https://github.com/ATOVproject/faderpunk/commit/1b9d10513b0fccf923d367e88b76872f50467938))
* **config:** separate layout from global config ([54d8690](https://github.com/ATOVproject/faderpunk/commit/54d869014c2299812519a4b47cc0b8a9a069a09f))
* **config:** set a param from configurator ([de47407](https://github.com/ATOVproject/faderpunk/commit/de47407a0ea913dcefe5767019b7a988b2661d00))
* **configurator:** deploy to Github pages ([a84aa5f](https://github.com/ATOVproject/faderpunk/commit/a84aa5f0d548b33d78e2722e2de2ae2b764ae791))
* **configurator:** implement layout setting ([17cb7b3](https://github.com/ATOVproject/faderpunk/commit/17cb7b338c8764302ada0ed4b54e7c74fbd5e2db))
* **configurator:** set custom layouts ([8902af6](https://github.com/ATOVproject/faderpunk/commit/8902af6f3f433e0046f3a445e4d1d1ed91483a10))
* decode large configuration messages ([e415f13](https://github.com/ATOVproject/faderpunk/commit/e415f13e740f2ac7efae0b40bdc85e65598376de))
* implement dynamic scene changes ([0a12ed6](https://github.com/ATOVproject/faderpunk/commit/0a12ed65d04c60a72a0a9dc9b218d6b34c605894))
* make max and midi channels CriticalSectionRawMutex Channels ([e0617e5](https://github.com/ATOVproject/faderpunk/commit/e0617e556b9a887034b695d6cd118cb8672d4d64))
* move param handler into param store ([27aee71](https://github.com/ATOVproject/faderpunk/commit/27aee71d40f784e74e65201195e7d071e3d9fca0))
* **params:** add Color param component in configurator ([8428a20](https://github.com/ATOVproject/faderpunk/commit/8428a2069de88721c4c2373792bc46f95794d57b))
* set clock sources using the configurator ([08f5312](https://github.com/ATOVproject/faderpunk/commit/08f53126e9e02a33855cb07861ad49d1c4b3c8cc))
* show params in configurator temp page ([99f8e69](https://github.com/ATOVproject/faderpunk/commit/99f8e696ff35a273907058d69d09a4ed2c1d87f2))
* **usb:** establish basic webusb connection ([6f3a418](https://github.com/ATOVproject/faderpunk/commit/6f3a4183bc3ab75ac49c3c28462d2f952a51ceee))
* **usb:** fix webusb windows compatibility ([fb01f98](https://github.com/ATOVproject/faderpunk/commit/fb01f981c64beb133b50f6072ae73fe30f113e3b))
* use batch messages for app listing ([da76ce1](https://github.com/ATOVproject/faderpunk/commit/da76ce1f72f577b91a74a1f3b4c101f88b33cfa9))


### Bug Fixes

* **configurator:** adjust for i2c global params ([0378d9b](https://github.com/ATOVproject/faderpunk/commit/0378d9b49e18e37b0179a113acb33ce53192f07d))
* **configurator:** adjust transformValues for 8 params ([34c7e08](https://github.com/ATOVproject/faderpunk/commit/34c7e0865c7476c1535dd17d778e71f093751869))
* **configurator:** check in pnpm-lock.yaml ([cc564fd](https://github.com/ATOVproject/faderpunk/commit/cc564fdc36461a7c818a7364ec19adf0e5bd2a64))
* restructure GlobalConfig to be Serialize, Deserialize ([b69c2ff](https://github.com/ATOVproject/faderpunk/commit/b69c2ff00d051807032c862c7e4320439dbb04e5))
