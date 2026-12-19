import { z } from "zod";
import { GlobalConfig, Param, Value } from "@atov/fp-config";

export const getParamSchema = (param: Param) => {
  switch (param.tag) {
    case "i32": {
      const { min, max } = param.value;
      const midpoint = Math.round((min + max) / 2);
      return z
        .object({
          tag: z.literal("i32"),
          value: z.number().int().min(min).max(max),
        })
        .default({ tag: "i32", value: midpoint });
    }
    case "f32": {
      const { min, max } = param.value;
      return z
        .object({
          tag: z.literal("f32"),
          value: z.number().min(min).max(max),
        })
        .default({ tag: "f32", value: 0.0 });
    }
    case "bool": {
      return z
        .object({
          tag: z.literal("bool"),
          value: z.boolean(),
        })
        .default({ tag: "bool", value: false });
    }
    case "Enum": {
      const choices = param.value.variants.map((_val, idx) => idx);
      if (choices.length === 0) {
        // This case should ideally not happen with valid params
        return z.never();
      }
      return z
        .object({
          tag: z.literal("Enum"),
          value: z.number().int().transform(BigInt),
        })
        .refine((val) => choices.includes(Number(val.value)), {
          message: "Invalid enum value",
        })
        .catch({ tag: "Enum", value: BigInt(choices[0]) });
    }
    case "Curve":
    case "Waveform":
    case "Range":
    case "Note": {
      const choices = param.value.variants.map((v) => v.tag);
      if (choices.length === 0) return z.never();
      const enumSchema = z.enum(choices as [string, ...string[]]);
      return z
        .object({
          tag: z.literal(param.tag),
          value: z.object({ tag: enumSchema }),
        })
        .catch({
          tag: param.tag,
          value: { tag: choices[0] },
        });
    }
    case "Color": {
      const choices = param.value.variants.map((v) => v.tag);
      if (choices.length === 0) return z.never();
      const enumSchema = z.enum(choices as [string, ...string[]]);
      return z
        .object({
          tag: z.literal(param.tag),
          value: z.object({ tag: enumSchema }),
        })
        .catch({
          tag: param.tag,
          value: { tag: choices[0] },
        });
    }
    case "MidiCc": {
      return z
        .object({
          tag: z.literal("MidiCc"),
          value: z.tuple([z.number().int().min(0).max(127)]),
        })
        .default({ tag: "MidiCc", value: [32] });
    }
    case "MidiChannel": {
      return z
        .object({
          tag: z.literal("MidiChannel"),
          value: z.tuple([z.number().int().min(0).max(15)]),
        })
        .default({ tag: "MidiChannel", value: [1] });
    }
    case "MidiNote": {
      return z
        .object({
          tag: z.literal("MidiNote"),
          value: z.tuple([z.number().int().min(0).max(127)]),
        })
        .default({ tag: "MidiNote", value: [0] });
    }
    case "MidiIn": {
      // MidiIn is a tuple struct: [[usb, din]]
      return z
        .object({
          tag: z.literal("MidiIn"),
          value: z.tuple([z.tuple([z.boolean(), z.boolean()])]),
        })
        .default({ tag: "MidiIn", value: [[true, true]] });
    }
    case "MidiOut": {
      // MidiOut is a tuple struct: [[usb, out1, out2]]
      return z
        .object({
          tag: z.literal("MidiOut"),
          value: z.tuple([z.tuple([z.boolean(), z.boolean(), z.boolean()])]),
        })
        .default({ tag: "MidiOut", value: [[true, true, true]] });
    }
    case "MidiNrpn": {
      return z
        .object({
          tag: z.literal("MidiNrpn"),
          value: z.boolean(),
        })
        .default({ tag: "MidiNrpn", value: false });
    }
    case "MidiMode": {
      // MidiMode is still enum-like with tag-based variants
      return z
        .object({
          tag: z.literal("MidiMode"),
          value: z.object({ tag: z.string() }),
        })
        .catch({
          tag: "MidiMode",
          value: { tag: "Note" },
        });
    }
    case "VoltPerOct": {
      return z
        .object({
          tag: z.literal("VoltPerOct"),
          value: z.union([
            z.object({ tag: z.enum(["Standard", "Buchla"]) }),
            z.object({
              tag: z.literal("Custom"),
              value: z.number().int().min(0).max(3),
            }),
          ]),
        })
        .catch({
          tag: "VoltPerOct",
          value: { tag: "Standard" },
        });
    }
    default: {
      return z.never();
    }
  }
};

export const parseParamValueFromFile = (
  param: Param,
  fileValue: Value | undefined,
): Value => {
  if (param.tag === "None") {
    throw new Error("Empty params are not allowed");
  }

  const schema = getParamSchema(param);
  const result = schema.safeParse(fileValue);

  if (result.success) {
    return result.data as Value;
  }

  // If parsing fails, return the schema's default value
  return schema.parse(undefined) as Value;
};

// Default GlobalConfig matching libfp defaults
export const defaultGlobalConfig: GlobalConfig = {
  aux: [
    { tag: "ClockOut", value: { tag: "_1" } },
    { tag: "None" },
    { tag: "None" },
  ],
  clock: {
    clock_src: { tag: "Internal" },
    ext_ppqn: 24,
    reset_src: { tag: "None" },
    internal_bpm: 120.0,
    swing_amount: 0,
  },
  i2c_mode: { tag: "Leader" },
  led_brightness: 150,
  midi: {
    outs: [
      {
        send_clock: true,
        send_transport: true,
        mode: { tag: "Local" },
      },
      {
        send_clock: true,
        send_transport: true,
        mode: { tag: "Local" },
      },
      {
        send_clock: true,
        send_transport: true,
        mode: { tag: "Local" },
      },
    ],
  },
  quantizer: {
    key: { tag: "Chromatic" },
    tonic: { tag: "C" },
  },
  takeover_mode: { tag: "Pickup" },
  custom_voct_curves: [
    { counts_per_oct: 0 },
    { counts_per_oct: 0 },
    { counts_per_oct: 0 },
    { counts_per_oct: 0 },
  ] as GlobalConfig["custom_voct_curves"],
  scene_scale: false,
  scene_clock: false,
};

// Lenient schema that validates structure but allows any valid tag values
const taggedObjectSchema = z.looseObject({ tag: z.string() });

const globalConfigSchema = z.object({
  aux: z.array(taggedObjectSchema).length(3),
  clock: z.object({
    clock_src: taggedObjectSchema,
    ext_ppqn: z
      .number()
      .int()
      .min(1)
      .max(96)
      .refine((n) => 24 % n === 0 || n % 24 === 0, {
        message: "External PPQN must be a divisor or multiple of 24",
      }),
    reset_src: taggedObjectSchema,
    internal_bpm: z.number().min(1).max(300),
    swing_amount: z.number().int().min(-35).max(35).default(0),
  }),
  i2c_mode: taggedObjectSchema,
  led_brightness: z.number().int().min(100).max(255),
  midi: z.object({
    outs: z
      .array(
        z.object({
          send_clock: z.boolean(),
          send_transport: z.boolean(),
          mode: taggedObjectSchema,
        }),
      )
      .length(3),
  }),
  quantizer: z.object({
    key: taggedObjectSchema,
    tonic: taggedObjectSchema,
  }),
  takeover_mode: taggedObjectSchema,
  // Absent in setup files saved before Custom V/Oct curves existed — default
  // to uncalibrated rather than failing the whole file.
  custom_voct_curves: z
    .array(z.object({ counts_per_oct: z.number().int().min(0).max(65535) }))
    .length(4)
    .default([
      { counts_per_oct: 0 },
      { counts_per_oct: 0 },
      { counts_per_oct: 0 },
      { counts_per_oct: 0 },
    ]),
  // Absent in setup files saved before scenes could store global settings.
  scene_scale: z.boolean().default(false),
  scene_clock: z.boolean().default(false),
});

export const parseGlobalConfigFromFile = (
  fileConfig: unknown,
): GlobalConfig => {
  const result = globalConfigSchema.safeParse(fileConfig);

  if (!result.success) {
    // If parsing fails, return the default config
    return defaultGlobalConfig;
  }

  // Manually construct a properly-typed GlobalConfig from validated data
  const validated = result.data;

  const config: GlobalConfig = {
    aux: [
      validated.aux[0],
      validated.aux[1],
      validated.aux[2],
    ] as GlobalConfig["aux"],
    clock: validated.clock as GlobalConfig["clock"],
    i2c_mode: validated.i2c_mode as GlobalConfig["i2c_mode"],
    led_brightness: validated.led_brightness,
    midi: {
      outs: [
        validated.midi.outs[0],
        validated.midi.outs[1],
        validated.midi.outs[2],
      ] as GlobalConfig["midi"]["outs"],
    },
    quantizer: validated.quantizer as GlobalConfig["quantizer"],
    takeover_mode: validated.takeover_mode as GlobalConfig["takeover_mode"],
    custom_voct_curves: [
      validated.custom_voct_curves[0],
      validated.custom_voct_curves[1],
      validated.custom_voct_curves[2],
      validated.custom_voct_curves[3],
    ] as GlobalConfig["custom_voct_curves"],
    scene_scale: validated.scene_scale,
    scene_clock: validated.scene_clock,
  };

  return config;
};
