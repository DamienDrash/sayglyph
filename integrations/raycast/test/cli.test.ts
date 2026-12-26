import assert from "node:assert/strict";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { addTerm, candidates, clean, findCli, history, run, transcribe } from "../src/cli.ts";

test("the tool is found, or the message says what to do", () => {
  assert.equal(findCli("", ["/nowhere", process.execPath]), process.execPath);
  assert.equal(findCli(` ${process.execPath} `, []), process.execPath);
  assert.throws(() => findCli("/nowhere/cli", [process.execPath]), /nowhere\/cli/);
  assert.throws(() => findCli(undefined, []), /not installed/);
  assert.ok(candidates("darwin", {}).every((p) => p.endsWith("sayglyph-cli")));
  assert.ok(candidates("win32", { LOCALAPPDATA: "C:\\L" }).every((p) => p.endsWith("sayglyph-cli.exe")));
});

test("a program that fails or answers nonsense is an error", async () => {
  await assert.rejects(run(process.execPath, []), Error);
  await assert.rejects(run("/nowhere/cli", ["stats"]), /ENOENT/);
});

// With the real tool, in an empty data folder and with a key of its own.
const cli = process.env.SAYGLYPH_CLI ?? "";
const skip = !existsSync(cli) && "set SAYGLYPH_CLI to the path of sayglyph-cli";
let home = "";
before(() => {
  home = mkdtempSync(join(tmpdir(), "sayglyph-raycast-"));
  process.env.SAYGLYPH_HOME = home;
  process.env.SAYGLYPH_DB_KEY = "11".repeat(32);
});
after(() => rmSync(home, { recursive: true, force: true }));

test("clean-up", { skip }, async () => {
  const { text } = await clean(cli, "um so we ship on friday", "formal");
  assert.match(text, /ship on friday/i);
  assert.doesNotMatch(text, /\bum\b/i);
  // Text that looks like an option is still text.
  assert.match((await clean(cli, "--help me", "casual")).text, /help me/i);
});

test("dictionary and history", { skip }, async () => {
  assert.equal((await addTerm(cli, "Kubernetes", "cooper netties")).id, 1);
  assert.equal((await addTerm(cli, "--dashes")).id, 2);
  assert.deepEqual(await history(cli, ""), []);
  assert.deepEqual(await history(cli, "--limit"), []);
});

test("errors of the tool are passed on", { skip }, async () => {
  await assert.rejects(transcribe(cli, "/nowhere.wav", true), (e: Error) => {
    assert.doesNotMatch(e.message, /^error/i);
    return e.message.length > 0;
  });
});
