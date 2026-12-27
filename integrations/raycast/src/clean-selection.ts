import { Clipboard, getPreferenceValues, getSelectedText, showToast, Toast } from "@raycast/api";
import { clean } from "./cli.ts";
import { cli, fail } from "./ui.ts";

export default async function Command() {
  try {
    const selected = await getSelectedText();
    if (!selected.trim()) throw new Error("Select some text first.");
    await showToast({ style: Toast.Style.Animated, title: "Cleaning up" });
    const { style } = getPreferenceValues<{ style?: string }>();
    const { text } = await clean(cli(), selected, style ?? "formal");
    await Clipboard.paste(text);
    await showToast({ style: Toast.Style.Success, title: "Cleaned up" });
  } catch (e) {
    await fail("Could not clean up the text", e);
  }
}
