# Changelog

## 0.10.8 (2026-12-21)

### Features

- AD Envelope — separate MIDI In and MIDI Out channels (#724)
- Configurator — hide params that don't apply to the current mode (#725)
- add ADSR 3ch and ADSR 4ch apps, moved from the community apps (#751)
- Aux jacks — add a Run gate out mode that is high while the clock is running (#760)
- Scenes — save and recall scale/tonic and tempo/swing (#763)
- Auto clock source (Aux > USB > DIN > Internal) (#762)
- Analog clock source, Clock in and Reset in Aux modes, Run gate in mode (#767)

### Fixes

- libfp + firmware — satisfy rustfmt/clippy from Rust 1.100.1 (#747)
- Turing+ — clock input stays at 0-10V regardless of the Range setting (#750)
- Clock apps — LEDs turn off when the clock stops (#748)
- MIDI to CV — Velocity restores on unmute, Velocity on Gate follows velocity (#749)
- Reset out — consistent 2 ms lead before the first clock out on MIDI Start, and the Run gate rises with the reset pulse (#761)
- ADSR 3ch/4ch — gate time off by default with a finer curve, optional retrigger (#766)

## 0.10.8-beta.0 (2026-12-21)

### Features

- AD Envelope — separate MIDI In and MIDI Out channels (#724)
- Configurator — hide params that don't apply to the current mode (#725)
- add ADSR 3ch and ADSR 4ch apps, moved from the community apps (#751)
- Aux jacks — add a Run gate out mode that is high while the clock is running (#760)
- Scenes — save and recall scale/tonic and tempo/swing (#763)
- Auto clock source (Aux > USB > DIN > Internal) (#762)
- Analog clock source, Clock in and Reset in Aux modes, Run gate in mode (#767)

### Fixes

- libfp + firmware — satisfy rustfmt/clippy from Rust 1.100.1 (#747)
- Turing+ — clock input stays at 0-10V regardless of the Range setting (#750)
- Clock apps — LEDs turn off when the clock stops (#748)
- MIDI to CV — Velocity restores on unmute, Velocity on Gate follows velocity (#749)
- Reset out — consistent 2 ms lead before the first clock out on MIDI Start, and the Run gate rises with the reset pulse (#761)
- ADSR 3ch/4ch — gate time off by default with a finer curve, optional retrigger (#766)

## 0.10.7 (2026-11-09)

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
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)
- Configurator — Device tab crash on apps with enum parameters (#720)
- FPApp — replacing an installed app in its slot keeps it in the layout (#740)
- Manual — fill documentation gaps found in audit (#735)

## 0.10.7-beta.2 (2026-10-25)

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
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)
- Configurator — Device tab crash on apps with enum parameters (#720)

## 0.10.7-beta.1 (2026-10-16)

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

### Fixes

- recognize FPApp tooling in scope checks (#665)
- announce only the apps that answered in the param batch (#690)
- guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree
- Automator reports its NRPN param as bool instead of MidiNrpn (#710)
- MIDI to CV NRPN input only reaches ~25% of the range (#711)
- MIDI to CV — raise Bend Range max to 60 st (full ±5V) (#718)

## 0.10.7-beta.0 (2026-09-29)

### Features

- add installable native community apps (#666)
- surface community apps in the configurator (#664)
- build the remaining community apps as installable fpapps (#677)
- resolve libfp lookup tables through the host (#686)
- raise installable app slots from four to eight (#687)
- resolve custom V/Oct curves in installed apps (#689)
- let apps mark their params changed for the configurator to poll
- Configurator: community app manuals, catalogue embed and versioned packages (#695)
- Configurator: sticky settings save bar, save buttons green when in sync (#698)

### Fixes

- recognize FPApp tooling in scope checks (#665)
- Firmware: announce only the apps that answered in the param batch (#690)
- Firmware/Configurator: guard an out-of-range layout_id, show a not-responding badge
- reboot before the task arena panics on an unpaid-for app type (#675)
- fpapp-sdk: mechanically guard the ABI minor level, document relaxed validation (#693)
- correct seq8 task pool cost and stale FPApp slot comments
- warn when the FPApp firmware ABI is built from a dirty tree

## 0.10.6 (2026-09-01)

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

## 0.10.6-beta.1 (2026-08-25)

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
- [i2c] coalesce controller updates instead of queuing stale values (#659)
- [panner] publish processed outputs over I2C (#659)
- [i2c] reuse GLOBAL_CHANNELS instead of a duplicate constant (#659)

## 0.10.6-beta.0 (2026-08-07)

### Features

- variable PPQN external clock input and phase-correct clock ticks (#579)
- Curve::Deadzone fader curve + wire into 8 apps (#578)
- automated gain calibration wizard with AUX frequency measurement (#574)

## 0.10.5 (2026-08-05)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)

## 0.10.5-beta.1 (2026-08-03)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)

## 0.10.5-beta.0 (2026-07-11)

### Features

- add Bernoulli Gate app (#573)
- move configurator protocol from WebUSB to MIDI SysEx (#590)

## 0.10.4 (2026-07-10)

### Fixes

- [rnd,rnd_plus] restore last color on unmute and fix mute toggling (#585)

## 0.10.3 (2026-07-06)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)

## 0.10.3-beta.1 (2026-06-23)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)

## 0.10.3-beta.0 (2026-06-12)

### Features

- [control] add Program Change button mode (#530)
- [seq8] sequencer improvements — slide, probability, direction (#531)
- [slew, quantizer, offset_att] add range param (#539)
- [turing] add gate output mode (#542)
- [tb3po] add TB-3PO acid pattern generator (#532)
- [quantizer] add 1.2V/Oct Buchla mode, Key::Off passthrough, and per-app bypass (#543)
- unified mute refactor across all apps (#537)
- [automator] add CV gesture looper app (#533)

## 0.10.2 (2026-05-04)

### Features

- show led info on scene button press (#489)
- add random+ app (#453)
- add clock divider+ app  (#456)
- add fp-grids app (#467)
- add swing option to clock (#491)
- per-note midi channels for fp-grids (#512)

### Fixes

- clippy issues

## 0.10.2-beta.0 (2026-04-17)

### Features

- show led info on scene button press (#489)
- add random+ app (#453)
- add clock divider+ app  (#456)
- add fp-grids app (#467)
- add swing option to clock (#491)

## 0.10.1 (2026-02-23)

### Features

- add jump and scale latch pickup modes
- add takeover modes to manual (#437)

## 0.10.1-beta.0 (2026-02-11)

### Features

- add jump and scale latch pickup modes

## 0.10.0 (2026-02-08)


### Features

* add specialized midi params ([b288f57](https://github.com/ATOVproject/faderpunk/commit/b288f5720255efaf136464408599725ac0be9adf))
* **midi:** midi out routing ([9d773b1](https://github.com/ATOVproject/faderpunk/commit/9d773b1806c5dbd52df542d4363190df5460756f))
* **quantizer:** add ability to get current scale in apps ([d421562](https://github.com/ATOVproject/faderpunk/commit/d42156201d3285cd4e3ea67002dfcb2d9afe041b))


### Bug Fixes

* **led:** increase dynamic range, simplify nomenclature ([0e31ec7](https://github.com/ATOVproject/faderpunk/commit/0e31ec763b87c831eba9ef241cc8ba6850e71987))
* **slew & follower:** extend slew range, added passthrough a minimum ([18f64cc](https://github.com/ATOVproject/faderpunk/commit/18f64cc6c8e078a5d16f7d1338a2d82fb1b3a976))

## 0.9.0 (2025-12-07)


### Features

* add possibility to save and recall app layouts & params ([e724ac0](https://github.com/ATOVproject/faderpunk/commit/e724ac087893a3beb53ea4e4f39449dbb238ea68))
* **calibration:** switch to fully automatic calibration ([f88604d](https://github.com/ATOVproject/faderpunk/commit/f88604d641a5aa1b2d2998f12faee275d71950f2))
* **configurator:** add factory reset function ([85dc047](https://github.com/ATOVproject/faderpunk/commit/85dc047d3a8b463a746925df9de9c8778841c739))
* **configurator:** add Key and Tonic mapping to the manual ([feeecf0](https://github.com/ATOVproject/faderpunk/commit/feeecf0016221613179044eb81c7932c2f2e023a))
* **panner:** add panner app ([d990c75](https://github.com/ATOVproject/faderpunk/commit/d990c752e5bdd51704a1323dfc798c50b7ba33e6))

## 0.8.2 (2025-10-24)


### Bug Fixes

* **control:** actually fix the bug causing CC not reaching 127 ([7cb3288](https://github.com/ATOVproject/faderpunk/commit/7cb32889f703d1b91c37b0da3318c1c559d80623))
* **control:** fix CC output not reaching 127 ([6c9baec](https://github.com/ATOVproject/faderpunk/commit/6c9baec9d2f47028ef23e492009cbb9de720eb1a))

## 0.8.1 (2025-10-08)


### Bug Fixes

* **quantizer:** increase codebook size for increased range ([291f35d](https://github.com/ATOVproject/faderpunk/commit/291f35da6f18adc0b2dfe52c8ed23b16ac0b32e4))

## 0.8.0 (2025-09-25)


### Features

* **configurator:** rename params, fix float field ([9349aa6](https://github.com/ATOVproject/faderpunk/commit/9349aa624432e3aef66b71a7a1a19e2b40dacef8))


### Bug Fixes

* **clock:** limit extra reset sources ([7fc8619](https://github.com/ATOVproject/faderpunk/commit/7fc861910648376d5f7963214c1c6f2a33df7bd5))

## 0.7.0 (2025-09-20)


### Features

* **configurator:** new app overview, get and set app params ([06bf6c3](https://github.com/ATOVproject/faderpunk/commit/06bf6c338f6abd07688952d88dcebd06dfadb8c6))


### Bug Fixes

* **configurator:** retain storage and parameters when app is moved ([6ea3cab](https://github.com/ATOVproject/faderpunk/commit/6ea3cab3c1e5ae7a8213c57c10b453972b2b48c0))

## 0.6.0 (2025-09-13)


### Features

* **app:** add color and icon config to apps ([35d19f9](https://github.com/ATOVproject/faderpunk/commit/35d19f92412597c0cb090c60d2c2ed06b4688342))
* **calibration:** move to fixed point calibration ([574d899](https://github.com/ATOVproject/faderpunk/commit/574d89908ff705ab428a040bd6e8b095978e82ee))
* **clock:** add analog clock out from internal clock ([7c3b619](https://github.com/ATOVproject/faderpunk/commit/7c3b619545862a5e22bd65f07dd9c37c0e3ca7c4))
* **clock:** add really long clock divisions ([1a15f70](https://github.com/ATOVproject/faderpunk/commit/1a15f70c0bf96e1b3351e92d5a31a69c9084b6df))
* **clock:** add reset out aux config option ([d021133](https://github.com/ATOVproject/faderpunk/commit/d02113302ed7f3cd45837acd013ff6b35e96eb3c))
* **configurator:** add note param (in case we need it) ([22f50b3](https://github.com/ATOVproject/faderpunk/commit/22f50b368c90d894d3ee6f791fe342f732906b52))
* **configurator:** add range param ([f5014a0](https://github.com/ATOVproject/faderpunk/commit/f5014a0ee0a53ffa0102d5e39f9750813ebf2ef6))
* **i2c:** i2c leader (16n compatibility mode) ([0123546](https://github.com/ATOVproject/faderpunk/commit/012354629fbc6462891a9df604250e9fa34cbea4))
* **layout:** make 16x control the default layout ([3480017](https://github.com/ATOVproject/faderpunk/commit/3480017b2a1748393b308712e8b974cb6e0438dc))
* select color and icons for all app. Rework app order ([e97a390](https://github.com/ATOVproject/faderpunk/commit/e97a390490ff0f9187f809f8231f308718efab98))


### Bug Fixes

* **clock:** prevent drift and stutter while changing bpm ([da6af19](https://github.com/ATOVproject/faderpunk/commit/da6af19d93e2e8b9ac3bd4814442ac2bfdda9238))
* exponential and logarithmic curves were switched ([6a2f311](https://github.com/ATOVproject/faderpunk/commit/6a2f3111712a0cb3a993bf2fae294efe3a6667bf))
* **quantizer:** use the first 16 scale from o_C ([9a0e5c7](https://github.com/ATOVproject/faderpunk/commit/9a0e5c7ae073458aee048ab5aa3ddba1b1bb5131))

## 0.5.0 (2025-09-04)


### Features

* **api:** complete rework of app parameter implementation ([8a6f44d](https://github.com/ATOVproject/faderpunk/commit/8a6f44dcefe066d20a1db0e81c96a3fa3caa1832))
* **api:** new color api and improved color consistency ([056761f](https://github.com/ATOVproject/faderpunk/commit/056761ff42a336f8836da01ec7a58c773b6e5598))
* **api:** use new latch in default and lfo ([9abe1cd](https://github.com/ATOVproject/faderpunk/commit/9abe1cdf27c78bd8dfc72cb3b2b946b15d2ea95d))
* **config:** add ability to change global config via faders ([9374b77](https://github.com/ATOVproject/faderpunk/commit/9374b779429b8bb6f242dca0ae5078368ad4ecd5))
* **config:** introduce more global settings, config task loop ([17e48d4](https://github.com/ATOVproject/faderpunk/commit/17e48d4a9f1fcf43130984e9adaa0505c5e2dae6))
* **cv2midi:** add cv2midi app ([ab4864f](https://github.com/ATOVproject/faderpunk/commit/ab4864f3714c9907dc485aaf77893b2ae5cd3d09))
* **euclid:** add euclid app ([2eaff71](https://github.com/ATOVproject/faderpunk/commit/2eaff715aacbcf0c1e643768ce9a9cf8348f67e4))
* **latch:** add third latch layer ([c827400](https://github.com/ATOVproject/faderpunk/commit/c82740005ad0829f4fd7eee9ef80a01389dc23cf))
* **leds:** improve led brightness and color apis ([4ff24e2](https://github.com/ATOVproject/faderpunk/commit/4ff24e20b812fcbcaa332297c126f82b072e2848))
* **quantizer:** rewrite quantizer, make it more predictable ([0c14ef6](https://github.com/ATOVproject/faderpunk/commit/0c14ef6f9d8561f74b9b85f157de4acbeaf19c08))


### Bug Fixes

* **clock:** adjust clock config only when it was changed ([9d53f36](https://github.com/ATOVproject/faderpunk/commit/9d53f36edf53b4cd33089df2a9dac831d012eab1))
* **euclid:** change description ([549611e](https://github.com/ATOVproject/faderpunk/commit/549611e2aa7ba9f721e04164a477ca0f5d0e58fa))
* **latch:** add jitter tolerance to latch ([95f4c67](https://github.com/ATOVproject/faderpunk/commit/95f4c67167bf42f58413b5635404e048dcc39818))
* **latch:** unlatch when target value is changed externally ([b2caa67](https://github.com/ATOVproject/faderpunk/commit/b2caa67eda5c78b3e695b51ad33dfdf7ccc95ad7))
* **layout:** allow for holes in layout ([20ff5bc](https://github.com/ATOVproject/faderpunk/commit/20ff5bc92461369f145b13716ba3fe45f93e3e4c))
* validate layout after loading from fram ([848e2aa](https://github.com/ATOVproject/faderpunk/commit/848e2aa79130d134737f66309c023211e041f861))

## 0.4.0 (2025-08-23)


### Features

* **midi2cv:** add midi2cv prototype app ([c005ac1](https://github.com/ATOVproject/faderpunk/commit/c005ac1c0d0d7b4827dcde9ff5f7a7057a3b015f))


### Bug Fixes

* **calibration:** fixes for semi-automatic calibration ([932321b](https://github.com/ATOVproject/faderpunk/commit/932321bad07da39aaa704c64fcc023f7399ea835))

## 0.3.0 (2025-08-20)


### Features

* add -5V to 5V range to manual calibration ([f6cee85](https://github.com/ATOVproject/faderpunk/commit/f6cee85878316bb552e7ba28f405bb2b6b556fcb))
* **calibration:** add first version of automatic calibration ([2679d6b](https://github.com/ATOVproject/faderpunk/commit/2679d6b955d5b2e50e9ac3028050ecac5450f90a))
* **calibration:** move manual calibration to i2c startup ([83a0c03](https://github.com/ATOVproject/faderpunk/commit/83a0c03e97c0fba81c4545b0734cb066556f4e1e))
* **config:** separate layout from global config ([54d8690](https://github.com/ATOVproject/faderpunk/commit/54d869014c2299812519a4b47cc0b8a9a069a09f))
* **i2c:** prepare for i2c leader/follower/calibration modes ([2269d84](https://github.com/ATOVproject/faderpunk/commit/2269d841e35dd07a73397bd2a234977b944e2fc7))
* improve semi-automatic calibration ([71d1f4e](https://github.com/ATOVproject/faderpunk/commit/71d1f4e46590adc99d62477ad577860ae5554331))
* move Range to libfp ([a349b55](https://github.com/ATOVproject/faderpunk/commit/a349b55924c98180409e89da698f7b392b2b9323))
* **params:** add Color param for configurator ([a7b2ee6](https://github.com/ATOVproject/faderpunk/commit/a7b2ee65cca6d0047b82097bace0d895a24ce4d2))
* **params:** bump app max param size to 8 ([7900abc](https://github.com/ATOVproject/faderpunk/commit/7900abc2e749ac0311d6d2100eb5ed8b6c865325))
* **params:** use .into() instead of .get() for Color ([818391b](https://github.com/ATOVproject/faderpunk/commit/818391b30f2e99d281965a63a27f0e84031ead7b))

## 0.2.2 (2025-08-14)


### Bug Fixes

* **default:** fix curve, slew and bipolar recall ([968d4df](https://github.com/ATOVproject/faderpunk/commit/968d4dfca3812f1f3f4084d8a9448b81b70a7603))

## 0.2.1 (2025-08-08)


### Bug Fixes

* **api:** rename Sawinv to SawInv ([9b18e3c](https://github.com/ATOVproject/faderpunk/commit/9b18e3c5f6fd4134e83119d209608b06f5a863e0))

## 0.2.0 (2025-08-08)


### Features

* **constants:** introduced some standard LED colors and intensities ([2e2baa3](https://github.com/ATOVproject/faderpunk/commit/2e2baa3f92c27a83cb1f276791162070a4610914))
* **deps:** downgrade heapless in libfp ([8ee90ca](https://github.com/ATOVproject/faderpunk/commit/8ee90ca18c7aa34a187fcea6edf41f057809765a))
* **lfo:** add inverted saw waveform ([b32c7bc](https://github.com/ATOVproject/faderpunk/commit/b32c7bc923010eb65ae5a7ba5b0072cf674aebc5))
* **quantizer:** add quantizer utility ([201a47b](https://github.com/ATOVproject/faderpunk/commit/201a47b3dc9beeaefd57f0f84931c4565e129385))
* **sequencer:** add legato ([e60b3ea](https://github.com/ATOVproject/faderpunk/commit/e60b3ea0cc56dc7d0d5663d92db181f37b6a761f))
* **utils:** add clickless function as public ([819042b](https://github.com/ATOVproject/faderpunk/commit/819042b4f788d795168c841473c8dd4ca56fc96b))


### Bug Fixes

* **constants:** adjust rgb to design guide value ([7e47192](https://github.com/ATOVproject/faderpunk/commit/7e47192926c1e4a0db9fcb3bb31059befad5d838))

## 0.1.0 (2025-07-19)


### Features

* add gen-bindings, restructure project ([0628406](https://github.com/ATOVproject/faderpunk/commit/06284069ff090d442f921713c12f794181328aab))
* **calibration:** add output calibration over i2c ([d8b25a1](https://github.com/ATOVproject/faderpunk/commit/d8b25a1d09294f39396d8960110223bdc71d24a6))
* **calibration:** i2c proto ping pong ([2c1d190](https://github.com/ATOVproject/faderpunk/commit/2c1d190ccb7a76c5bc61cc96cae9749a6277a833))
* **configurator:** implement layout setting ([17cb7b3](https://github.com/ATOVproject/faderpunk/commit/17cb7b338c8764302ada0ed4b54e7c74fbd5e2db))
* **libfp:** add value transformation for Enum/usize ([354cc98](https://github.com/ATOVproject/faderpunk/commit/354cc9854b99208b14a8df37b6a34a3a1d556972))
* merge config crate into libfp ([d69da45](https://github.com/ATOVproject/faderpunk/commit/d69da45ed8b4a60fd020ce567328b348cf475319))
* move BrightnessExt to libfp ([0972e2d](https://github.com/ATOVproject/faderpunk/commit/0972e2d192cc615ebb831a273bf71dedaa7c2af0))
* simplify cross core message routing ([7030d14](https://github.com/ATOVproject/faderpunk/commit/7030d14cc1027c85a48fc73501f91bbe267496bb))
* **utils:** add attenuverter and slew_limiter ([c1c30f0](https://github.com/ATOVproject/faderpunk/commit/c1c30f071c615727c122f4d5196ce5448689ff31))
* **utils:** introduce some useful functions ([26432b4](https://github.com/ATOVproject/faderpunk/commit/26432b4f7b922dd988da904411f4d00642fcb1a3))


### Bug Fixes

* clock fixes and clock debug app ([2f39258](https://github.com/ATOVproject/faderpunk/commit/2f392588048dae6c361383c2fe4aac4ee508c464))
* **midi:** proper midi 1 implementation using midly ([ea38aca](https://github.com/ATOVproject/faderpunk/commit/ea38aca53bb42330f03e86fbb0a78933aeedeb91))
* **utils:** add clamps to spliters ([77301e1](https://github.com/ATOVproject/faderpunk/commit/77301e12ecb98787822de16729c31c17a60318b1))
