import type { ClockSrc } from "@atov/fp-config";
import { Input } from "@heroui/input";
import { SelectItem } from "@heroui/select";
import { Tooltip } from "@heroui/tooltip";
import classNames from "classnames";
import { Controller, useFormContext, useWatch } from "react-hook-form";
import { Icon } from "../Icon";
import { inputProps } from "../input/defaultProps";
import type { Inputs } from "../SettingsTab";
import { ControlledSelect } from "./ControlledFields";

interface ClockSrcItem {
  key: ClockSrc["tag"];
  value: string;
  icon?: string;
  iconClass?: string;
}

const clockSrcItems: ClockSrcItem[] = [
  { key: "Auto", value: "Auto", icon: "shuffle" },
  { key: "Analog", value: "Analog", icon: "sine" },
  { key: "Internal", value: "Internal", icon: "timer" },
  { key: "MidiIn", value: "MIDI In", icon: "midi" },
  { key: "MidiUsb", value: "MIDI USB", icon: "usb" },
];

export const ClockSettings = () => {
  const { control } = useFormContext<Inputs>();
  const [clockSrc, auxAtom, auxMeteor, auxCube] = useWatch({
    control,
    name: ["clockSrc", "auxAtom", "auxMeteor", "auxCube"],
  });
  // Analog follows nothing until an AUX jack is set to Clock in.
  const noClockIn =
    clockSrc === "Analog" && ![auxAtom, auxMeteor, auxCube].includes("ClockIn");

  return (
    <div className="mb-12">
      <h2 className="text-yellow-fp mb-4 text-sm font-bold uppercase">Clock</h2>
      <div className="grid grid-cols-4 gap-x-16 gap-y-8 px-4">
        <ControlledSelect
          name="clockSrc"
          control={control}
          items={clockSrcItems}
          label="Clock source"
          placeholder="Clock source"
        >
          {(item) => (
            <SelectItem
              startContent={
                (item as ClockSrcItem).icon ? (
                  <Icon
                    className={classNames(
                      "h-5 w-5",
                      (item as ClockSrcItem).iconClass,
                    )}
                    name={(item as ClockSrcItem).icon!}
                  />
                ) : undefined
              }
            >
              {item.value}
            </SelectItem>
          )}
        </ControlledSelect>
        <Controller
          name="internalBpm"
          control={control}
          render={({ field }) => (
            <Input
              {...inputProps}
              label="Internal BPM"
              type="number"
              inputMode="decimal"
              min={45.0}
              max={300.0}
              step="any"
              value={String(field.value)}
              onChange={(e) => field.onChange(Number(e.target.value))}
              onBlur={field.onBlur}
            />
          )}
        />
        <Controller
          name="swingAmount"
          control={control}
          render={({ field }) => (
            <Input
              {...inputProps}
              classNames={{
                ...inputProps.classNames,
                label: "font-medium w-full",
              }}
              label={
                <div className="flex w-full items-center justify-between gap-1">
                  <span>Swing</span>
                  <Tooltip
                    content="-35..+35, 0 = straight. Applied at the 16th-note level."
                    showArrow={true}
                  >
                    <button type="button" className="cursor-help">
                      <Icon className="h-4 w-4" name="info" />
                    </button>
                  </Tooltip>
                </div>
              }
              type="number"
              inputMode="numeric"
              min={-35}
              max={35}
              step={1}
              value={String(field.value)}
              onChange={(e) => field.onChange(Number(e.target.value))}
              onBlur={field.onBlur}
            />
          )}
        />
      </div>
      {noClockIn && (
        <p className="mt-4 px-4 text-red-300" role="alert">
          The clock source is Analog, but no AUX jack is set to Clock in. The
          clock will not run until you set one in the AUX Jacks section below.
        </p>
      )}
    </div>
  );
};
