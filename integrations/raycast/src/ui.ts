import { getPreferenceValues, showToast, Toast } from "@raycast/api";
import { findCli } from "./cli.ts";

export const cli = () => findCli(getPreferenceValues<{ cliPath?: string }>().cliPath);

export const fail = (title: string, e: unknown) =>
  showToast({ style: Toast.Style.Failure, title, message: e instanceof Error ? e.message : String(e) });
