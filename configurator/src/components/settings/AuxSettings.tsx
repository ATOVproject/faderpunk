import type { AuxJackMode, ClockDivision } from "@atov/fp-config";
import { Select, SelectItem } from "@heroui/select";
import { useEffect } from "react";
import { Controller, useFormContext } from "react-hook-form";

import { Icon } from "../Icon";
import { selectProps } from "../input/defaultProps";
import type { Inputs } from "../SettingsTab";
import { ControlledSelect } from "./ControlledFields";

interface AuxJackModeItem {
  key: AuxJackMode["tag"];
  value: string;
}

const auxJackModeItems: AuxJackModeItem[] = [
  { key: "None", value: "None" },
  { key: "ClockOut", value: "Clock out" },
  { key: "ResetOut", value: "Reset out" },
  { key: "RunGateOut", value: "Run gate out" },
  { key: "RunGateIn", value: "Run gate in" },
  { key: "ClockIn", value: "Clock in" },
  { key: "ResetIn", value: "Reset in" },
];

// Integral ratios of the internal 24 PPQN clock: divisors are multiplied up,
// multiples divided down. Must stay in sync with the firmware's
// `effective_ppqn` and the validator in utils/validators.ts.
const clockInPpqnItems = [
  { key: "1", value: "1 PPQN (quarter notes)" },
  { key: "2", value: "2 PPQN (8th notes)" },
  { key: "3", value: "3 PPQN (8th triplets)" },
  { key: "4", value: "4 PPQN (16th notes)" },
  { key: "6", value: "6 PPQN (16th triplets)" },
  { key: "8", value: "8 PPQN (32nd notes)" },
  { key: "12", value: "12 PPQN (32nd triplets)" },
  { key: "24", value: "24 PPQN (MIDI / DIN sync)" },
  { key: "48", value: "48 PPQN" },
  { key: "96", value: "96 PPQN" },
];

type PpqnField = "auxAtomPpqn" | "auxMeteorPpqn" | "auxCubePpqn";

const ClockInPpqn = ({ name }: { name: PpqnField }) => {
  const { control } = useFormContext<Inputs>();
  return (
    <Controller
      name={name}
      control={control}
      render={({ field }) => (
        <Select
          {...selectProps}
          label="Clock PPQN"
          placeholder="Clock PPQN"
          selectedKeys={[String(field.value ?? 24)]}
          onSelectionChange={(keys) => {
            if (keys.currentKey) {
              field.onChange(Number(keys.currentKey));
            }
          }}
          items={clockInPpqnItems}
        >
          {(item) => <SelectItem>{item.value}</SelectItem>}
        </Select>
      )}
    />
  );
};

interface DivisionItem {
  key: ClockDivision["tag"];
  value: string;
}

const auxDivisionItems: DivisionItem[] = [
  { key: "_1", value: "24 PPQN" },
  { key: "_2", value: "12 PPQN" },
  { key: "_4", value: "6 PPQN" },
  { key: "_6", value: "4 PPQN" },
  { key: "_8", value: "3 PPQN" },
  { key: "_12", value: "2 PPQN" },
  { key: "_24", value: "1 PPQN" },
  { key: "_96", value: "1 Bar" },
  { key: "_192", value: "2 Bars" },
  { key: "_384", value: "4 Bars" },
];

export const AuxSettings = () => {
  const { control, setValue, watch } = useFormContext<Inputs>();

  const [atomMode, meteorMode, cubeMode] = watch([
    "auxAtom",
    "auxMeteor",
    "auxCube",
  ]);

  // Only Auto and Analog listen to an analog clock: with Internal or a MIDI
  // clock source there is nothing a Clock in jack could drive.
  const clockSrc = watch("clockSrc");
  const clockInAllowed = clockSrc === "Auto" || clockSrc === "Analog";
  const clockInProps = {
    disabledKeys: clockInAllowed ? [] : ["ClockIn"],
  };

  useEffect(() => {
    if (clockInAllowed) {
      return;
    }
    (
      [
        ["auxAtom", atomMode],
        ["auxMeteor", meteorMode],
        ["auxCube", cubeMode],
      ] as const
    ).forEach(([name, mode]) => {
      if (mode === "ClockIn") {
        setValue(name, "None", { shouldDirty: true });
      }
    });
  }, [clockInAllowed, atomMode, meteorMode, cubeMode, setValue]);

  return (
    <div className="mb-12">
      <h2 className="text-yellow-fp mb-4 text-sm font-bold uppercase">
        Aux Jacks
      </h2>
      <div className="grid grid-cols-4 gap-x-16 gap-y-8 px-4">
        <div className="flex flex-col gap-y-4">
          <ControlledSelect
            name="auxAtom"
            control={control}
            items={auxJackModeItems}
            selectProps={clockInProps}
            label={
              <div className="flex items-center">
                <Icon className="text-cyan-fp h-4 w-4" name="atom" />
                Atom Mode
              </div>
            }
            placeholder="Atom Mode"
          >
            {(item) => <SelectItem>{item.value}</SelectItem>}
          </ControlledSelect>
          {atomMode == "ClockIn" && <ClockInPpqn name="auxAtomPpqn" />}
          {atomMode == "ClockOut" && (
            <ControlledSelect
              name="auxAtomDiv"
              control={control}
              items={auxDivisionItems}
              label="Division"
              placeholder="Division"
            >
              {(item) => <SelectItem>{item.value}</SelectItem>}
            </ControlledSelect>
          )}
        </div>
        <div className="flex flex-col gap-y-4">
          <ControlledSelect
            name="auxMeteor"
            control={control}
            items={auxJackModeItems}
            selectProps={clockInProps}
            label={
              <div className="flex items-center">
                <Icon className="text-yellow-fp h-4 w-4" name="meteor" />
                Meteor Mode
              </div>
            }
            placeholder="Meteor Mode"
          >
            {(item) => <SelectItem>{item.value}</SelectItem>}
          </ControlledSelect>
          {meteorMode == "ClockIn" && <ClockInPpqn name="auxMeteorPpqn" />}
          {meteorMode == "ClockOut" && (
            <ControlledSelect
              name="auxMeteorDiv"
              control={control}
              items={auxDivisionItems}
              label="Division"
              placeholder="Division"
            >
              {(item) => <SelectItem>{item.value}</SelectItem>}
            </ControlledSelect>
          )}
        </div>
        <div className="flex flex-col gap-y-4">
          <ControlledSelect
            name="auxCube"
            control={control}
            items={auxJackModeItems}
            selectProps={clockInProps}
            label={
              <div className="flex items-center">
                <Icon className="text-pink-fp h-4 w-4" name="cube" />
                Cube Mode
              </div>
            }
            placeholder="Cube Mode"
          >
            {(item) => <SelectItem>{item.value}</SelectItem>}
          </ControlledSelect>
          {cubeMode == "ClockIn" && <ClockInPpqn name="auxCubePpqn" />}
          {cubeMode == "ClockOut" && (
            <ControlledSelect
              name="auxCubeDiv"
              control={control}
              items={auxDivisionItems}
              label="Division"
              placeholder="Division"
            >
              {(item) => <SelectItem>{item.value}</SelectItem>}
            </ControlledSelect>
          )}
        </div>
      </div>
    </div>
  );
};
