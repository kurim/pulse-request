import { createSignal } from "solid-js";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";

export type UpdateState = "idle" | "checking" | "none" | "available" | "installing" | "error";
export const [updateState, setUpdateState] = createSignal<UpdateState>("idle");
export const [updateError, setUpdateError] = createSignal("");
let found: Update | null = null;
export const availableVersion = () => found?.version ?? "";

export async function checkForUpdate() {
  setUpdateState("checking");
  try {
    found = await check();
    setUpdateState(found ? "available" : "none");
  } catch (e) {
    setUpdateError(String(e));
    setUpdateState("error");
  }
}

export async function installUpdate() {
  if (!found) return;
  setUpdateState("installing");
  try {
    await found.downloadAndInstall();
    await relaunch();
  } catch (e) {
    setUpdateError(String(e));
    setUpdateState("error");
  }
}
