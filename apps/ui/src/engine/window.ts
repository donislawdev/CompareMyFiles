import { invoke } from "@tauri-apps/api/core";
import type { Engine } from "./contract.ts";

/** The engine of the program, outside the window. */
export const engine: Engine = {
  version: () => invoke<string>("engine_version"),
};
