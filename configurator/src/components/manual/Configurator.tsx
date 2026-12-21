import { H2, H3, H4, H5, List } from "./Shared";

export const Configurator = () => (
  <>
    <H2 id="configurator">Faderpunk Configurator</H2>
    <p>
      <strong>The Configurator is a core component of Faderpunk.</strong>
      <br />
      It's the tool you'll use to create app layouts, edit app parameters, and
      modify internal settings of the Faderpunk device.
    </p>
    <p>
      The Configurator connects to your Faderpunk using{" "}
      <strong>Web MIDI</strong>, a browser API for talking to MIDI devices. Most
      modern browsers support it.
    </p>

    <H3 id="compatible-browsers">Compatible Browsers with Web MIDI Support:</H3>
    <List>
      <li>Google Chrome</li>
      <li>Microsoft Edge</li>
      <li>Mozilla Firefox</li>
      <li>Brave</li>
      <li>Vivaldi</li>
    </List>
    <p>
      <strong>Safari does not support Web MIDI</strong> and can't be used to
      connect to a Faderpunk.
    </p>

    <p>
      To get started, open a compatible browser and visit{" "}
      <a className="font-semibold underline" href="https://faderpunk.io">
        https://faderpunk.io
      </a>
      .
      <br />
      Click <strong>"Connect Device"</strong>. The first time you connect, your
      browser will ask permission to allow MIDI (SysEx) access — click{" "}
      <strong>Allow</strong>. There's no device picker to navigate: once
      permission is granted, the Configurator automatically finds your Faderpunk
      among the available MIDI ports.
    </p>
    <p>
      Once connected, you'll be greeted by the Configurator interface, which
      consists of <strong>three tabs</strong>:
    </p>
    <List>
      <li>
        <strong>Device Tab</strong> – Edit the layout and adjust parameters of
        the apps loaded in your configuration.
      </li>
      <li>
        <strong>Apps Tab</strong> – Choose which apps to include in your layout.
      </li>
      <li>
        <strong>Settings Tab</strong> – Modify global configurations of the
        Faderpunk device.
      </li>
      <li>
        <strong>Community Tab</strong> – Browse the community app catalogue, and
        find out how to submit your own app or report a bug.
      </li>
    </List>

    <H3 id="device-tab">Device Tab</H3>

    <img
      className="my-6"
      alt="Screenshot of the device overview in the Faderpunk configurator"
      src="/img/configurator-device.png"
    />

    <p>The Device tab is divided into two sections:</p>

    <H4>Channel Overview</H4>
    <p>
      At the top, you'll find the <strong>Channel Overview</strong>, which
      provides a visual representation of the apps currently loaded on your
      Faderpunk.
    </p>
    <p>
      Clicking on this graphic opens the <strong>Edit Layout</strong> interface.
      Here, you can drag and drop apps to assign them to different channels.
      Clicking on an app within the layout editor allows you to{" "}
      <strong>remove</strong> it from the layout.
    </p>
    <p>
      To confirm your changes, click <strong>Save</strong>. This extra step
      helps prevent accidental modifications and loss of work.
      <br />
      Clicking <strong>Save</strong> will apply the new layout, while{" "}
      <strong>Cancel</strong> will discard the changes and return you to the
      main Device tab.
    </p>

    <H4>Active Apps</H4>
    <p>This section lets you edit the parameters of each loaded app.</p>
    <p>
      All apps currently installed on your Faderpunk are listed here in order.
      Each entry displays the app's name, its assigned channel, and the number
      of slots it occupies.
    </p>
    <p>
      To edit an app's parameters, simply click on it. A menu will appear below,
      allowing you to adjust its settings.
    </p>
    <p>
      Just like with the layout, you must click <strong>Save</strong> to apply
      changes to each individual app. This safeguard ensures that no unintended
      modifications are made.
    </p>
    <p>
      If an app declares parameters but never answers a request for them, its
      card shows a red <strong>Not responding</strong> badge and no parameter
      form instead of an empty or misleading one. This can happen if the app
      itself is unresponsive—an installed community app that's{" "}
      <strong>Stopped</strong> is one way to end up here; see{" "}
      <a className="underline" href="#installed-apps-tab">
        Installed Apps
      </a>{" "}
      below.
    </p>

    <H3 id="apps-tab">Apps Tab</H3>

    <img
      className="my-6"
      alt="Screenshot of the apps tab in the Faderpunk configurator"
      src="/img/configurator-apps.png"
    />

    <p>
      The Apps tab is where you select the apps you'd like to include in your
      layout. It consists of three sections:
    </p>

    <H4>Channel Overview</H4>
    <p>
      This section is identical to the one in the Device tab. It provides a
      visual representation of your current layout and allows you to rearrange
      apps across channels.
    </p>

    <H4>Available Apps List</H4>
    <p>
      Apps are listed here in order of the number of channels they use, followed
      by alphabetical order.
    </p>
    <p>
      Clicking on an app opens the <strong>Add App</strong> pop-up, where you
      can place the selected app into your layout. This pop-up also displays:
    </p>
    <List>
      <li>The app's available parameters</li>
      <li>The number of channels it occupies</li>
      <li>A link to the app's manual</li>
    </List>
    <p>
      Within the Add App interface, you can drag and drop not only the new app
      but also the apps already loaded on your Faderpunk. This allows for
      flexible layout adjustments.
    </p>
    <p>
      If there are no available channels for the selected app, you'll see the
      message:
    </p>
    <p>
      <strong>
        "I can't find space for the app. Try to remove apps or move them
        around."
      </strong>
    </p>
    <p>
      In this case, you can rearrange or delete apps just as you would in the
      Edit Layout pop-up.
    </p>

    <H4 id="installed-apps-tab">Installed Apps</H4>
    <p>
      The <strong>Installed Apps</strong> section lets you add community-made
      apps to your Faderpunk without reflashing firmware. There are eight
      independent slots; each shows <strong>Empty</strong>,{" "}
      <strong>Installed</strong>, or <strong>Stopped</strong>.
    </p>
    <p>
      Click <strong>Install</strong> (or <strong>Replace</strong> on an occupied
      slot) and choose a <code>.fpapp</code> file. A review panel then shows:
    </p>
    <List>
      <li>The app's name, version, and author</li>
      <li>Its description</li>
      <li>
        A warning if it doesn't match your Faderpunk's firmware, in which case
        installing stays disabled
      </li>
    </List>
    <p>
      Check <strong>"I trust this app and its source"</strong> to enable{" "}
      <strong>Install</strong>. Once installed, the app appears under{" "}
      <strong>Community Apps</strong> in the Available Apps List above and can
      be added to your layout like any official app.
    </p>
    <p>
      Clicking <strong>Remove</strong> asks for confirmation, since it also
      removes the app from any channel currently using it.
    </p>
    <p>
      A <strong>Stopped</strong> slot means that app hung the device; it's held
      back from running until you replace or remove it. See{" "}
      <a className="underline" href="#factory-reset">
        Factory Reset
      </a>{" "}
      in Troubleshooting if you can't reach the Configurator to do that.
    </p>

    <H3 id="settings-tab">Settings Tab</H3>

    <img
      className="my-6"
      alt="Screenshot of the settings tab in the Faderpunk configurator"
      src="/img/configurator-settings.png"
    />

    <p>
      In this tab, you can edit the <strong>global parameters</strong> of your
      Faderpunk device.
    </p>

    <H4 id="settings-clock">Clock Section</H4>
    <p>Here you can configure the clock behavior:</p>
    <List>
      <li>
        <strong>Clock Source</strong>: Choose between:
        <List>
          <li>
            Auto (the default; follows the best clock it finds, see below)
          </li>
          <li>Analog (a clock on an AUX jack, see below)</li>
          <li>Internal</li>
          <li>MIDI-In (3.5mm jack)</li>
          <li>MIDI USB</li>
        </List>
      </li>
    </List>
    <p>
      <strong>Analog</strong> follows a clock patched into an AUX jack that is
      set to <em>Clock in</em> (Atom first, then Meteor, then Cube). Set the
      resolution of the incoming clock on the jack itself: it is set per jack,
      from 1 to 96 PPQN, and below 24 the clock is multiplied up. With Analog
      the pulses are the transport: when they stop, the clock stops, and{" "}
      <strong>Scene + Shift</strong> does nothing.
    </p>
    <p>
      <strong>Auto</strong> picks the clock source for you. In order of
      priority, it follows an analog clock on an AUX jack set to Clock in (Atom,
      Meteor, then Cube), then MIDI USB, then MIDI-In, and otherwise runs the
      internal clock. The other sources above stay available whenever you want
      to force one.
    </p>
    <List>
      <li>
        An AUX jack only counts as a clock input while it is set to{" "}
        <em>Clock in</em>. Jacks set to <em>None</em>, <em>Reset in</em> or an
        output mode are not followed.
      </li>
      <li>
        A source takes over after a few clock pulses, or immediately on a MIDI
        Start or Continue. A higher priority source wins, so patching a clock
        into an AUX jack takes over from MIDI.
      </li>
      <li>
        If a MIDI clock disappears without a Stop (for example a pulled cable),
        the clock keeps running at the last tempo and passes to the next source
        or to the internal clock. If it sends a Stop, the clock stops and that
        source is ignored until it sends Start or Continue again.
      </li>
      <li>
        If an analog clock stops, the clock stops too, as an analog clock has no
        start or stop of its own. Start the internal clock again with{" "}
        <strong>Scene + Shift</strong>.
      </li>
      <li>
        A MIDI clock that never sent a Start never takes over the internal
        clock, so a drum machine that streams clock all day can't hijack it. It
        is only picked up when another source that was running the clock is
        lost. Send a Start from the device to make it drive the clock.
      </li>
    </List>
    <p>
      A <strong>reset</strong> input is an AUX jack set to <em>Reset in</em>. A
      pulse on it resets the clock, whatever the clock source is.
    </p>
    <List>
      <li>
        <strong>BPM</strong>: Set the BPM for the internal clock.
        <br />
        You can also adjust BPM manually using <strong>Scene + Fader 16</strong>
        .
      </li>
    </List>

    <H4 id="settings-quantizer">Quantizer</H4>
    <p>Configure the internal quantizer used across all apps:</p>
    <List>
      <li>
        <strong>Scale</strong> and <strong>Tonic</strong> can be set here.
      </li>
      <li>
        To adjust manually:
        <List>
          <li>
            Change <strong>Scale</strong> with <strong>Scene + Fader 4</strong>
          </li>
          <li>
            Change <strong>Tonic</strong> with <strong>Scene + Fader 5</strong>
          </li>
        </List>
      </li>
    </List>
    <p>The following scales are available:</p>
    <List>
      <li>Chromatic</li>
      <li>Ionian</li>
      <li>Dorian</li>
      <li>Phrygian</li>
      <li>Lydian</li>
      <li>Mixolydian</li>
      <li>Aeolian</li>
      <li>Locrian</li>
      <li>Blues Major</li>
      <li>Blues Minor</li>
      <li>Pentatonic Major</li>
      <li>Pentatonic Minor</li>
      <li>Folk</li>
      <li>Japanese</li>
      <li>Gamelan</li>
      <li>Hungarian Minor</li>
    </List>
    <p>Refer to each app's manual to check if it uses the global quantizer.</p>

    <H4 id="settings-midi">MIDI</H4>
    <p>
      Here you can configure which MIDI data is transmitted to each MIDI output,
      essentially allowing Faderpunk to function as a MIDI router. You can also
      choose whether the clock—configured in the <strong>CLOCK</strong>{" "}
      section—is sent to each output.
    </p>

    <List>
      <li>
        <strong>None</strong>
      </li>
      No MIDI is sent to this output.
      <li>
        <strong>Local</strong>
      </li>
      Only MIDI generated by the <strong>apps</strong> is sent to this output.
      <li>
        <strong>MIDI Thru</strong>
      </li>
      Only MIDI received from the selected source is forwarded to this output.
      <li>
        <strong>MIDI Merge</strong>
      </li>
      Both MIDI generated by the <strong>apps</strong> and MIDI received from
      the selected source are sent to this output.
    </List>

    <H4 id="settings-i2c">I²C Configuration</H4>
    <p>
      Faderpunk can operate as either a <strong>Leader</strong> or{" "}
      <strong>Follower</strong> on the I²C bus. You can set this behavior in the
      Settings tab; reboot Faderpunk after changing it.
    </p>
    <p>
      Leader mode discovers supported followers once, 10 seconds after startup,
      and requires pull-up resistors on SDA and SCL. Only apps with an I²C
      output—currently <strong>Control</strong> and <strong>Panner</strong>—send
      controller values; faders are not broadcast automatically.
    </p>
    <p>
      To control a disting NT, configure the NT&apos;s follower address as{" "}
      <code>0x31</code>. Faderpunk then uses the ER-301-compatible{" "}
      <code>0x11</code> controller message supported by the NT. The NT address
      is configurable and is not always <code>0x31</code>.
    </p>

    <H4 id="settings-aux">AUX Jacks</H4>
    <p>
      Configure AUX jacks as <strong>clock outputs</strong>,{" "}
      <strong>reset outputs</strong>, <strong>run gate outputs</strong>,{" "}
      <strong>run gate inputs</strong>, <strong>clock inputs</strong> or{" "}
      <strong>reset inputs</strong>.
    </p>
    <p>
      A clock input listens for an analog clock at the PPQN you choose under it.
      It is what the <strong>Analog</strong> and <strong>Auto</strong> clock
      sources follow. A reset input resets the clock on every pulse.
    </p>
    <p>
      A run gate output is high while the clock is running and low while it is
      stopped. With the internal clock and with MIDI clock, it goes high on
      Start or Continue and low on Stop. On Start it rises at the same moment as
      the reset pulse, and the first clock out follows 2 ms later, so the gate
      can also serve as a reset trigger. With an analog clock input, it goes
      high just before the first clock pulse comes through and low shortly after
      the pulses stop.
    </p>
    <p>
      A run gate input starts and stops the internal clock from a gate. A high
      gate starts the clock from the beginning, as with Start, and a low gate
      stops it. It does the same as <strong>Scene + Shift</strong>, so it only
      controls the internal clock and is ignored while the clock source is MIDI
      or an analog clock. The clock follows the gate level when the mode is set
      and at power-up.
    </p>
    <p>
      <strong>Available clock output resolutions:</strong>
    </p>
    <List>
      <li>24 PPQN</li>
      <li>12 PPQN</li>
      <li>6 PPQN</li>
      <li>4 PPQN</li>
      <li>3 PPQN</li>
      <li>2 PPQN</li>
      <li>1 PPQN</li>
      <li>1 bar</li>
      <li>2 bars</li>
      <li>4 bars</li>
    </List>

    <H4 id="settings-voct">Custom V/Oct Calibration</H4>
    <p>
      Faderpunk stores up to{" "}
      <strong>four custom V/Oct calibration curves</strong> (Custom 1–4). This
      allows Faderpunk to achieve near-perfect tracking with any V/Oct
      oscillator, regardless of the calibration of either the target oscillator
      or the Faderpunk itself. It can even allow oscillators that are not
      designed to run on 1V/Oct to track with the pitched apps on Faderpunk.
      Once calibrated, any app that has a <strong>1V/Oct</strong> parameter can
      use one of the custom curves instead of the default standard tracking.
    </p>
    <p>
      Each curve shows its measured gain next to the curve name (e.g.,{" "}
      <em>0.998 V/Oct</em>), or <em>Not calibrated</em> if no measurement has
      been taken yet. Click <strong>Calibrate</strong> next to a curve to open
      the calibration wizard. The wizard offers two modes:{" "}
      <strong>Automated</strong>, where Faderpunk measures the VCO frequency
      itself via an AUX jack, and <strong>Manual</strong>, where you read the
      frequency off an external tuner.
    </p>
    <H5>What you need</H5>
    <List>
      <li>
        A VCO with a V/Oct input connected to one of the 16 Faderpunk output
        jacks
      </li>
      <li>
        For Automated mode: the VCO audio output connected to one of the three
        AUX jacks (Atom, Meteor, or Cube) — Faderpunk measures the frequency
        itself
      </li>
      <li>
        For Manual mode: a tuner with a frequency meter (hardware or software)
        connected to the VCO audio output
      </li>
    </List>
    <p>
      If an app is currently assigned to the output jack you calibrate on,
      Faderpunk temporarily evicts it for the duration of the calibration and
      restores it automatically afterward — there's no need to free up the jack
      first.
    </p>
    <H5>Automated calibration wizard</H5>
    <List>
      <li>
        <strong>Setup</strong> — Select <strong>Automated</strong>, the
        Faderpunk output jack connected to the VCO V/Oct input, and the AUX jack
        connected to the VCO audio output. Click <strong>Start</strong>.
      </li>
      <li>
        <strong>1V measurement</strong> — Faderpunk outputs 1V and measures the
        frequency on the AUX jack automatically.
      </li>
      <li>
        <strong>4V measurement</strong> — Faderpunk outputs 4V and measures
        again. The V/Oct gain is calculated from the two readings.
      </li>
      <li>
        <strong>Confirm</strong> — Faderpunk outputs one calibrated octave above
        1V and re-measures automatically, showing the deviation in cents. Click{" "}
        <strong>Save</strong> if the result looks accurate, or{" "}
        <strong>Recalibrate</strong> to start again.
      </li>
    </List>
    <H5>Manual calibration wizard</H5>
    <List>
      <li>
        <strong>Setup</strong> — Select <strong>Manual</strong> and the
        Faderpunk output jack connected to the VCO V/Oct input. Click{" "}
        <strong>Start</strong>.
      </li>
      <li>
        <strong>1V measurement</strong> — Faderpunk outputs 1V. Read the
        frequency from your tuner and enter it, then click <strong>Next</strong>
        .
      </li>
      <li>
        <strong>4V measurement</strong> — Faderpunk outputs 4V. Read the new
        frequency from your tuner and enter it, then click{" "}
        <strong>Calculate</strong>.
      </li>
      <li>
        <strong>Confirm</strong> — The calculated V/Oct gain is displayed. Click{" "}
        <strong>Save</strong> to store the calibration, or{" "}
        <strong>Recalibrate</strong> to start again.
      </li>
    </List>
    <p>
      The calibration is saved into the device's global configuration. It
      survives power cycles and is included when you export a setup file. Apps
      that use the calibrated curve automatically apply the correction without
      needing to be reconfigured.
    </p>

    <H4 id="settings-misc">Miscellaneous</H4>
    <List>
      <li>
        <strong>LED Brightness</strong>: Adjust the brightness of the device's
        LEDs.
        <br />
        You can also change this manually using <strong>Scene + Fader 1</strong>
        .
      </li>
      <li>
        <strong>Fader Takeover Mode</strong>: Controls how faders regain control
        of a value after switching layers, recalling a scene, or changing pages
        within an app.
        <List>
          <li>
            <strong>Pickup (Default)</strong> – The fader has no effect until it
            physically crosses the stored value. Prevents unintended jumps.
          </li>
          <li>
            <strong>Jump</strong> – The fader immediately takes control on the
            first movement, with no pickup delay.
          </li>
          <li>
            <strong>Scale</strong> – The output gradually converges toward the
            fader position as you move it, providing a smooth transition.
          </li>
        </List>
      </li>
      <li>
        <strong>Save scale &amp; tonic in scenes</strong>: When enabled, saving
        a scene also stores the quantizer <strong>scale and root note</strong>,
        and recalling the scene restores them. Off by default.
      </li>
      <li>
        <strong>Save tempo &amp; swing in scenes</strong>: When enabled, saving
        a scene also stores the internal <strong>BPM and swing</strong>, and
        recalling the scene restores them. BPM is stored as a whole number. Off
        by default.
        <br />A scene only restores what was enabled when it was saved, and
        scenes without a stored value leave the setting unchanged.
      </li>
    </List>

    <H4 id="settings-save-recall">Save & Recall Setup</H4>
    <p>
      At the bottom of the Settings tab, you'll find controls for saving and
      recalling your Faderpunk setup. Keep in mind that scenes are currently{" "}
      <strong>not</strong> saved with the setup.
    </p>
    <H5>Saving a Setup</H5>
    <p>To save your current configuration:</p>
    <List>
      <li>
        Enter a name for your setup in the File name field (defaults to
        "faderpunk-setup")
      </li>
      <li>
        Optionally, expand <strong>Add description</strong> to include notes
        about your setup
      </li>
      <li>
        Click <strong>Save current Setup</strong>
      </li>
    </List>
    <p>
      This saves your complete Faderpunk configuration as a .json file, which
      will be downloaded to your computer. The setup file includes:
    </p>
    <List>
      <li>
        <strong>Channel layout</strong> – Which apps are assigned to which
        channels
      </li>
      <li>
        <strong>App parameters</strong> – All parameter values for each loaded
        app
      </li>
      <li>
        <strong>Global configuration</strong> – Clock settings, quantizer
        settings, I²C mode, AUX jack configuration, and LED brightness
      </li>
    </List>
    <p>Saving setups is useful for:</p>
    <List>
      <li>Creating backup configurations</li>
      <li>Setting up different performance layouts</li>
      <li>Sharing complete configurations between devices</li>
      <li>Switching between different creative workflows</li>
    </List>
    <H5>Recalling a Setup</H5>
    <p>To recall a previously saved setup:</p>
    <List>
      <li>
        Click <strong>Choose Setup file</strong> and select a .json setup file
        from your computer
      </li>
      <li>The selected filename will appear next to the button</li>
      <li>
        Click <strong>Load</strong> to open the recall interface
      </li>
    </List>
    <p>
      In the recall interface, you can choose which parts of the setup to apply:
    </p>
    <List>
      <li>
        <strong>Recall all app parameters</strong> – If enabled, all app
        parameter values from the setup file will be applied to your device
      </li>
      <li>
        <strong>Recall global configuration</strong> – If enabled, all device
        settings will be restored
      </li>
    </List>
    <p>
      The channel layout is always applied when recalling a setup. You can
      preview the layout in the visual editor before confirming.
    </p>
    <p>
      Click <strong>Load</strong> to apply the setup, or <strong>Cancel</strong>{" "}
      to abort. Make sure to save your current setup first if you want to
      preserve it.
    </p>

    <H3 id="community-tab">Community Tab</H3>
    <p>
      The Community tab is home to apps made by Faderpunk players and
      developers. These are unofficial and unmaintained by ATOV. It has notes on
      how to submit your own app and where to report bugs or give feedback,
      then:
    </p>

    <H4>Community Manual</H4>
    <p>
      A catalogue of every community app, with each app's manual and
      downloadable <code>.fpapp</code> file, and links to community-built tools.
      Apps you've installed are installed from the{" "}
      <a className="underline" href="#installed-apps-tab">
        Installed Apps
      </a>{" "}
      section of the Apps tab; under each one, <strong>Read manual</strong>{" "}
      opens its manual in the Manual tab, in the{" "}
      <a className="underline" href="#installed-community-apps">
        Installed Community Apps
      </a>{" "}
      section.
    </p>
  </>
);
