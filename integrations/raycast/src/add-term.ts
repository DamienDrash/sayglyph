import { type LaunchProps, showHUD } from "@raycast/api";
import { addTerm } from "./cli.ts";
import { cli, fail } from "./ui.ts";

export default async function Command(props: LaunchProps<{ arguments: { term: string; heardAs?: string } }>) {
  const term = props.arguments.term.trim();
  try {
    await addTerm(cli(), term, props.arguments.heardAs?.trim());
    await showHUD(`Sayglyph now spells it “${term}”`);
  } catch (e) {
    await fail("Could not add the term", e);
  }
}
