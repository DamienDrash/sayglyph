import { Action, ActionPanel, Detail, Form, showToast, Toast, useNavigation } from "@raycast/api";
import { useEffect, useState } from "react";
import { transcribe } from "./cli.ts";
import { cli, fail } from "./ui.ts";

function Result({ file, cleanUp }: { file: string; cleanUp: boolean }) {
  const [text, setText] = useState<string>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    const stop = new AbortController();
    (async () => {
      try {
        setText((await transcribe(cli(), file, cleanUp, stop.signal)).text);
      } catch (e) {
        if (stop.signal.aborted) return;
        setError(e instanceof Error ? e.message : String(e));
        await fail("Could not transcribe the file", e);
      }
    })();
    return () => stop.abort();
  }, [file, cleanUp]);
  const loading = text === undefined && error === undefined;
  return (
    <Detail
      isLoading={loading}
      markdown={error ?? (loading ? "Transcribing on this computer…" : text || "No speech was recognised.")}
      actions={
        text ? (
          <ActionPanel>
            <Action.CopyToClipboard content={text} />
            <Action.Paste content={text} />
          </ActionPanel>
        ) : undefined
      }
    />
  );
}

export default function Command() {
  const { push } = useNavigation();
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Transcribe"
            onSubmit={async (v: { file: string[]; cleanUp: boolean }) => {
              if (!v.file[0]) {
                await showToast({ style: Toast.Style.Failure, title: "Choose an audio file" });
                return;
              }
              push(<Result file={v.file[0]} cleanUp={v.cleanUp} />);
            }}
          />
        </ActionPanel>
      }
    >
      <Form.FilePicker id="file" title="Audio file" allowMultipleSelection={false} />
      <Form.Checkbox id="cleanUp" label="Clean up the text" defaultValue={true} />
    </Form>
  );
}
