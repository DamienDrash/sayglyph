import { Action, ActionPanel, List } from "@raycast/api";
import { useEffect, useState } from "react";
import { history, type HistoryEntry } from "./cli.ts";
import { cli, fail } from "./ui.ts";

export default function Command() {
  const [search, setSearch] = useState("");
  const [entries, setEntries] = useState<HistoryEntry[]>();
  useEffect(() => {
    const stop = new AbortController();
    (async () => {
      try {
        setEntries(await history(cli(), search.trim(), stop.signal));
      } catch (e) {
        if (stop.signal.aborted) return;
        setEntries([]);
        await fail("Could not read the history", e);
      }
    })();
    return () => stop.abort();
  }, [search]);
  return (
    <List isLoading={!entries} onSearchTextChange={setSearch} throttle searchBarPlaceholder="Search your dictations">
      <List.EmptyView title="No dictations found" />
      {entries?.map((e) => (
        <List.Item
          key={e.id}
          title={e.final_text.replace(/\s+/g, " ")}
          subtitle={e.app_name ?? undefined}
          accessories={[{ date: new Date(e.created_at) }]}
          actions={
            <ActionPanel>
              <Action.Paste content={e.final_text} />
              <Action.CopyToClipboard content={e.final_text} />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}
