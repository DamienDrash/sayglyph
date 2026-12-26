// Runs Sayglyph's command line tool. Nothing here imports Raycast, so that
// it can be tested with plain Node.
import { spawn } from "node:child_process";
import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

export interface HistoryEntry {
  id: number;
  created_at: string;
  app_name: string | null;
  final_text: string;
  words: number;
}

/** The usual places of the tool, most likely first. */
export function candidates(platform: string = process.platform, env: NodeJS.ProcessEnv = process.env): string[] {
  if (platform === "win32") {
    const local = env.LOCALAPPDATA ?? join(homedir(), "AppData", "Local");
    const programs = env.ProgramFiles ?? "C:\\Program Files";
    return [
      join(local, "Sayglyph", "sayglyph-cli.exe"),
      join(programs, "Sayglyph", "sayglyph-cli.exe"),
      join(homedir(), "scoop", "apps", "sayglyph", "current", "sayglyph-cli.exe"),
    ];
  }
  const inApp = "Sayglyph.app/Contents/MacOS/sayglyph-cli";
  return [join("/Applications", inApp), join(homedir(), "Applications", inApp)];
}

export function findCli(preferred?: string, places: string[] = candidates()): string {
  const own = preferred?.trim();
  if (own) {
    if (existsSync(own)) return own;
    throw new Error(`There is no ${own}. Check the path in the extension's settings.`);
  }
  const found = places.find((p) => existsSync(p));
  if (!found) throw new Error("Sayglyph is not installed, or not in the usual place. Set its path in the settings.");
  return found;
}

/** Runs one command with `--json`. Text goes in through stdin, never as an argument others can see. */
export function run<T>(cli: string, args: string[], input = "", signal?: AbortSignal): Promise<T> {
  return new Promise((resolve, reject) => {
    const child = spawn(cli, ["--json", ...args], { signal, windowsHide: true });
    const out: Buffer[] = [];
    const err: Buffer[] = [];
    child.stdout.on("data", (b: Buffer) => out.push(b));
    child.stderr.on("data", (b: Buffer) => err.push(b));
    child.stdin.on("error", () => {}); // the tool may end before it has read everything
    child.on("error", reject);
    child.on("close", (code) => {
      if (code !== 0) {
        const lines = Buffer.concat(err).toString("utf8").trim().split("\n");
        const line = lines.find((l) => /^error:/i.test(l)) ?? lines.at(-1) ?? "";
        return reject(new Error(line.replace(/^error:\s*/i, "") || `Sayglyph ended with status ${code}`));
      }
      try {
        resolve(JSON.parse(Buffer.concat(out).toString("utf8")) as T);
      } catch {
        reject(new Error("Sayglyph gave an answer this extension does not understand."));
      }
    });
    child.stdin.end(input);
  });
}

export const clean = (cli: string, text: string, style: string) =>
  run<{ text: string }>(cli, ["clean", "--style", style, "-"], text);

export const transcribe = (cli: string, file: string, cleanUp: boolean, signal?: AbortSignal) =>
  run<{ text: string }>(cli, ["transcribe", ...(cleanUp ? [] : ["--raw"]), "--", file], "", signal);

export const history = (cli: string, search: string, signal?: AbortSignal) =>
  run<HistoryEntry[]>(
    cli,
    ["history", "list", "--limit", "50", ...(search ? [`--search=${search}`] : [])],
    "",
    signal,
  );

export const addTerm = (cli: string, term: string, heardAs?: string) =>
  run<{ id: number }>(cli, ["dict", "add", ...(heardAs ? [`--heard-as=${heardAs}`] : []), "--", term]);
