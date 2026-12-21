import type {
  AuxJackMode,
  ClockDivision,
  ClockSrc,
  FixedLengthArray,
  GlobalConfig,
  I2cMode,
  Key,
  latch,
  MidiOutConfig,
  MidiOutMode,
  Note,
  ResetSrc,
} from "@atov/fp-config";
import { useCallback, useEffect, useState } from "react";
import { FormProvider, type SubmitHandler, useForm } from "react-hook-form";
import { useStore } from "../store";
import { setGlobalConfig } from "../utils/config";
import { ButtonPrimary } from "./Button";
import { Icon } from "./Icon";
import { SaveLoadSetup } from "./SaveLoadSetup";
import { AuxSettings } from "./settings/AuxSettings";
import { ClockSettings } from "./settings/ClockSettings";
import { FactoryReset } from "./settings/FactoryReset";
import { I2cSettings } from "./settings/I2cSettings";
import { MidiSettings } from "./settings/MidiSettings";
import { MiscSettings } from "./settings/MiscSettings";
import { QuantizerSettings } from "./settings/QuantizerSettings";
import { VoOctCurvesSettings } from "./settings/VoOctCurvesSettings";

interface SettingsFormProps {
  config: GlobalConfig;
}

export interface Inputs {
  auxAtom: AuxJackMode["tag"];
  auxMeteor: AuxJackMode["tag"];
  auxCube: AuxJackMode["tag"];
  auxAtomDiv?: ClockDivision["tag"];
  auxMeteorDiv?: ClockDivision["tag"];
  auxCubeDiv?: ClockDivision["tag"];
  auxAtomPpqn?: number;
  auxMeteorPpqn?: number;
  auxCubePpqn?: number;
  clockSrc: ClockSrc["tag"];
  extPpqn: number;
  i2cMode: I2cMode["tag"];
  internalBpm: number;
  swingAmount: number;
  ledBrightness: number;
  resetSrc: ResetSrc["tag"];
  quantizerKey: Key["tag"];
  quantizerTonic: Note["tag"];
  takeoverMode: latch.TakeoverMode["tag"];
  sceneScale: boolean;
  sceneClock: boolean;
  // MIDI USB
  midiUsbMode: MidiOutMode["tag"];
  midiUsbSendClock: boolean;
  midiUsbSendTransport: boolean;
  midiUsbSourceUsb: boolean;
  midiUsbSourceDin: boolean;
  // MIDI Out 1
  midiOut1Mode: MidiOutMode["tag"];
  midiOut1SendClock: boolean;
  midiOut1SendTransport: boolean;
  midiOut1SourceUsb: boolean;
  midiOut1SourceDin: boolean;
  // MIDI Out 2
  midiOut2Mode: MidiOutMode["tag"];
  midiOut2SendClock: boolean;
  midiOut2SendTransport: boolean;
  midiOut2SourceUsb: boolean;
  midiOut2SourceDin: boolean;
}

const SettingsForm = ({ config }: SettingsFormProps) => {
  const { device, isSimulator, deviceVersion, setConfig } = useStore();

  // Helper to extract MIDI output config values
  const getMidiOutValues = (index: number) => {
    const out = config.midi.outs[index];
    const mode = out.mode.tag;

    if (mode === "MidiThru" || mode === "MidiMerge") {
      return {
        mode: mode,
        sendClock: out.send_clock,
        sendTransport: out.send_transport,
        sourceUsb: out.mode.value.sources[0][0],
        sourceDin: out.mode.value.sources[0][1],
      };
    }

    return {
      mode: mode as "None" | "Local",
      sendClock: out.send_clock,
      sendTransport: out.send_transport,
      sourceUsb: false,
      sourceDin: false,
    };
  };

  const midiUsb = getMidiOutValues(0);
  const midiOut1 = getMidiOutValues(1);
  const midiOut2 = getMidiOutValues(2);

  const methods = useForm<Inputs>({
    values: {
      auxAtom: config.aux[0].tag,
      auxMeteor: config.aux[1].tag,
      auxCube: config.aux[2].tag,
      auxAtomDiv:
        config.aux[0].tag === "ClockOut" ? config.aux[0].value.tag : undefined,
      auxMeteorDiv:
        config.aux[1].tag === "ClockOut" ? config.aux[1].value.tag : undefined,
      auxCubeDiv:
        config.aux[2].tag === "ClockOut" ? config.aux[2].value.tag : undefined,
      auxAtomPpqn:
        config.aux[0].tag === "ClockIn" ? config.aux[0].value : undefined,
      auxMeteorPpqn:
        config.aux[1].tag === "ClockIn" ? config.aux[1].value : undefined,
      auxCubePpqn:
        config.aux[2].tag === "ClockIn" ? config.aux[2].value : undefined,
      clockSrc: config.clock.clock_src.tag,
      extPpqn: config.clock.ext_ppqn,
      resetSrc: config.clock.reset_src.tag,
      internalBpm: config.clock.internal_bpm,
      swingAmount: config.clock.swing_amount,
      i2cMode: config.i2c_mode.tag,
      quantizerKey: config.quantizer.key.tag,
      quantizerTonic: config.quantizer.tonic.tag,
      ledBrightness: config.led_brightness,
      takeoverMode: config.takeover_mode.tag,
      sceneScale: config.scene_scale,
      sceneClock: config.scene_clock,
      // MIDI USB
      midiUsbMode: midiUsb.mode,
      midiUsbSendClock: midiUsb.sendClock,
      midiUsbSendTransport: midiUsb.sendTransport,
      midiUsbSourceUsb: midiUsb.sourceUsb,
      midiUsbSourceDin: midiUsb.sourceDin,
      // MIDI Out 1
      midiOut1Mode: midiOut1.mode,
      midiOut1SendClock: midiOut1.sendClock,
      midiOut1SendTransport: midiOut1.sendTransport,
      midiOut1SourceUsb: midiOut1.sourceUsb,
      midiOut1SourceDin: midiOut1.sourceDin,
      // MIDI Out 2
      midiOut2Mode: midiOut2.mode,
      midiOut2SendClock: midiOut2.sendClock,
      midiOut2SendTransport: midiOut2.sendTransport,
      midiOut2SourceUsb: midiOut2.sourceUsb,
      midiOut2SourceDin: midiOut2.sourceDin,
    },
  });
  const [configuratorVersion, setConfiguratorVersion] = useState<string>("");
  const {
    handleSubmit,
    formState: { isSubmitting, isDirty },
  } = methods;

  // `values` above resets the form's baseline whenever the store config
  // changes, so a clean form means the settings match the device.
  const inSync = !isDirty;

  const onSubmit: SubmitHandler<Inputs> = useCallback(
    async (formValues: Inputs) => {
      if (device && !isSimulator) {
        const updatedConfig = transformFormToGlobalConfig(formValues, config);
        await setGlobalConfig(device, updatedConfig);
        setConfig(updatedConfig);
      } else if (isSimulator) {
        const updatedConfig = transformFormToGlobalConfig(formValues, config);
        setConfig(updatedConfig);
      }
    },
    [device, isSimulator, setConfig, config],
  );

  useEffect(() => {
    const getVersion = async () => {
      const packageJson = await import("../../package.json");
      setConfiguratorVersion(packageJson.version);
    };
    getVersion();
  }, []);

  return (
    <FormProvider {...methods}>
      <form onSubmit={handleSubmit(onSubmit)}>
        <ClockSettings />
        <AuxSettings />
        <QuantizerSettings />
        <MidiSettings />
        <I2cSettings />
        <MiscSettings />
        <VoOctCurvesSettings config={config} />
        <SaveLoadSetup />
        <FactoryReset />
        <div className="sticky bottom-0 z-10 -mx-4 flex items-center justify-between bg-gray-500/95 px-4 py-4 backdrop-blur">
          <p>
            Your current version: Faderpunk v{deviceVersion}, Configurator v
            {configuratorVersion}
          </p>
          <ButtonPrimary
            color={inSync ? "success" : "primary"}
            isDisabled={isSubmitting}
            isLoading={isSubmitting}
            startContent={
              inSync ? <Icon className="h-5 w-5" name="check" /> : undefined
            }
            type="submit"
          >
            {inSync ? "Saved" : "Save"}
          </ButtonPrimary>
        </div>
      </form>
    </FormProvider>
  );
};

interface Props {
  config?: GlobalConfig;
}

export const SettingsTab = ({ config }: Props) => {
  // TODO: loading skeleton
  if (!config) {
    return null;
  }

  return <SettingsForm config={config} />;
};

const buildAuxJackMode = (
  modeTag: AuxJackMode["tag"],
  divTag?: ClockDivision["tag"],
  ppqn?: number,
): AuxJackMode => {
  if (modeTag === "ClockOut") {
    // Default to _24 if for some reason a division isn't provided for ClockOut mode
    return { tag: "ClockOut", value: { tag: divTag ?? "_24" } };
  }
  if (modeTag === "ClockIn") {
    return { tag: "ClockIn", value: ppqn ?? 24 };
  }
  return {
    tag: modeTag as
      "None" | "ResetOut" | "RunGateOut" | "RunGateIn" | "ResetIn",
  };
};

const buildMidiOutConfig = (
  mode: MidiOutMode["tag"],
  sendClock: boolean,
  sendTransport: boolean,
  sourceUsb: boolean,
  sourceDin: boolean,
): MidiOutConfig => {
  if (mode === "MidiThru" || mode === "MidiMerge") {
    // MidiIn is a tuple struct: [FixedLengthArray<boolean, 2>]
    const sources = [
      [sourceUsb, sourceDin] as FixedLengthArray<boolean, 2>,
    ] as [FixedLengthArray<boolean, 2>];

    return {
      send_clock: sendClock,
      send_transport: sendTransport,
      mode: {
        tag: mode,
        value: {
          sources,
        },
      },
    };
  }

  return {
    send_clock: sendClock,
    send_transport: sendTransport,
    mode: { tag: mode },
  };
};

const transformFormToGlobalConfig = (
  formValues: Inputs,
  currentConfig: GlobalConfig,
): GlobalConfig => {
  const auxArray = [
    buildAuxJackMode(
      formValues.auxAtom,
      formValues.auxAtomDiv,
      formValues.auxAtomPpqn,
    ),
    buildAuxJackMode(
      formValues.auxMeteor,
      formValues.auxMeteorDiv,
      formValues.auxMeteorPpqn,
    ),
    buildAuxJackMode(
      formValues.auxCube,
      formValues.auxCubeDiv,
      formValues.auxCubePpqn,
    ),
  ] as FixedLengthArray<AuxJackMode, 3>;

  const midiOutsArray = [
    buildMidiOutConfig(
      formValues.midiUsbMode,
      formValues.midiUsbSendClock,
      formValues.midiUsbSendTransport,
      false, // USB output cannot route from USB input
      true, // USB output always routes from DIN (only valid source)
    ),
    buildMidiOutConfig(
      formValues.midiOut1Mode,
      formValues.midiOut1SendClock,
      formValues.midiOut1SendTransport,
      formValues.midiOut1SourceUsb,
      formValues.midiOut1SourceDin,
    ),
    buildMidiOutConfig(
      formValues.midiOut2Mode,
      formValues.midiOut2SendClock,
      formValues.midiOut2SendTransport,
      formValues.midiOut2SourceUsb,
      formValues.midiOut2SourceDin,
    ),
  ] as FixedLengthArray<MidiOutConfig, 3>;

  return {
    aux: auxArray,
    clock: {
      clock_src: { tag: formValues.clockSrc },
      ext_ppqn: formValues.extPpqn,
      reset_src: { tag: formValues.resetSrc },
      internal_bpm: formValues.internalBpm,
      swing_amount: formValues.swingAmount,
    },
    i2c_mode: { tag: formValues.i2cMode },
    led_brightness: formValues.ledBrightness,
    midi: {
      outs: midiOutsArray,
    },
    quantizer: {
      key: { tag: formValues.quantizerKey },
      tonic: { tag: formValues.quantizerTonic },
    },
    takeover_mode: { tag: formValues.takeoverMode },
    custom_voct_curves: currentConfig.custom_voct_curves,
    scene_scale: formValues.sceneScale,
    scene_clock: formValues.sceneClock,
  };
};
