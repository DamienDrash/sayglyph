<script lang="ts">
  import Keys from "../components/Keys.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import { app } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import { MOD } from "../lib/platform";

  const sc = $derived(app.view?.shortcut);
  const TROUBLE = ["noText", "nothingHeard", "wrongWords", "noPaste", "password", "emoji"] as const;
  const TOPICS = ["styles", "dictionary", "snippets", "command"] as const;
</script>

<PageHeader title={t("help.title")}>
  {#snippet sub()}
    <p>{t("help.lead")}</p>
  {/snippet}
  {#snippet actions()}
    <button type="button" onclick={() => (app.forceOnboarding = true)}>{t("help.rerunOnboarding")}</button>
  {/snippet}
</PageHeader>

<section class="card" aria-labelledby="hp-keys">
  <h2 id="hp-keys">{t("help.shortcuts")}</h2>
  <table class="keys">
    <tbody>
      <tr><th scope="row">{#if sc}<Keys caps={sc.caps} />{/if} <span class="muted small">{t("help.holdIt")}</span></th><td>{t("help.k.dictate")}</td></tr>
      <tr><th scope="row">{#if sc}<Keys caps={sc.caps} twice />{#if sc.space_hands_free} · <Keys caps={[...sc.caps, "space"]} />{/if}{/if}</th><td>{t("help.k.handsFree")}</td></tr>
      <tr><th scope="row">{#if sc}<Keys caps={sc.command_caps} />{/if}</th><td>{t("help.k.command")}</td></tr>
      <tr><th scope="row"><kbd class="key">esc</kbd></th><td>{t("help.k.cancel")}</td></tr>
      <tr><th scope="row"><span class="keys" dir="ltr"><kbd class="key">{MOD}1</kbd> – <kbd class="key">{MOD}8</kbd></span></th><td>{t("help.k.screens")}</td></tr>
      <tr><th scope="row"><kbd class="key" dir="ltr">{MOD}K</kbd></th><td>{t("help.k.search")}</td></tr>
      <tr><th scope="row"><kbd class="key" dir="ltr">{MOD}B</kbd></th><td>{t("help.k.sidebar")}</td></tr>
      <tr><th scope="row"><span class="keys" dir="ltr"><kbd class="key">tab</kbd> · <kbd class="key">⇧</kbd>+<kbd class="key">tab</kbd></span></th><td>{t("help.k.tab")}</td></tr>
      <tr><th scope="row"><span class="keys" dir="ltr"><kbd class="key">↑</kbd><kbd class="key">↓</kbd><kbd class="key">←</kbd><kbd class="key">→</kbd></span></th><td>{t("help.k.arrows")}</td></tr>
      <tr><th scope="row"><kbd class="key">esc</kbd></th><td>{t("help.k.dialogs")}</td></tr>
      <tr><th scope="row"><span class="keys" dir="ltr"><kbd class="key">{MOD}+</kbd> <kbd class="key">{MOD}−</kbd> <kbd class="key">{MOD}0</kbd></span></th><td>{t("help.k.zoom")}</td></tr>
    </tbody>
  </table>
  <p class="small muted">{t("help.otherKey")}</p>
</section>

<div class="topics">
  {#each TOPICS as k (k)}
    <section class="card" aria-labelledby="hp-{k}">
      <h2 id="hp-{k}">{t(`help.topics.${k}.title`)}</h2>
      <p>{t(`help.topics.${k}.text`)}</p>
      <p class="small muted">{t(`help.topics.${k}.tip`)}</p>
    </section>
  {/each}
</div>

<section class="card" aria-labelledby="hp-a11y">
  <h2 id="hp-a11y">{t("help.a11yTitle")}</h2>
  <ul class="plain">
    <li>{t("help.a11y1")}</li>
    <li>{t("help.a11y2")}</li>
    <li>{t("help.a11y3")}</li>
  </ul>
</section>

<section class="card" aria-labelledby="hp-privacy">
  <h2 id="hp-privacy">{t("help.privacyTitle")}</h2>
  <p>{t("help.privacyText")}</p>
  <ul class="plain">
    <li>{t("help.privacy1")}</li>
    <li>{t("help.privacy2")}</li>
    <li>{t("help.privacy3")}</li>
    <li>{t("help.privacy4")}</li>
  </ul>
</section>

<section class="card" aria-labelledby="hp-mcp">
  <div class="card-head">
    <h2 id="hp-mcp">{t("help.mcpTitle")}</h2>
    <span class="label">MCP</span>
  </div>
  <p>{t("help.mcpText")}</p>
  <pre class="code"><code>sayglyph mcp</code></pre>
  <p class="small muted">{t("help.mcpClaude")}</p>
  <pre class="code"><code>claude mcp add sayglyph -- sayglyph mcp</code></pre>
  <p class="small muted">{t("help.mcpNote")}</p>
</section>

<section class="card" aria-labelledby="hp-trouble">
  <h2 id="hp-trouble">{t("help.troubleTitle")}</h2>
  <dl class="trouble">
    {#each TROUBLE as k (k)}
      <dt>{t(`help.trouble.${k}.q`)}</dt>
      <dd>{t(`help.trouble.${k}.a`)}</dd>
    {/each}
  </dl>
  <div class="actions">
    {#if app.info && Object.keys(app.info.permissions).length}
      <button type="button" onclick={() => app.go("settings", "permissions")}>{t("help.checkPermissions")}</button>
    {/if}
    <button type="button" onclick={() => app.go("models")}>{t("help.checkModels")}</button>
  </div>
</section>

<style>
  .keys th {
    white-space: nowrap;
    width: 240px;
    font-size: 12px;
    color: var(--text-3);
  }
  .topics {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0 40px;
  }
  .topics h2 {
    margin-top: 0;
  }
  @media (max-width: 1000px) {
    .topics {
      grid-template-columns: 1fr;
    }
  }
  .plain {
    margin: 0;
    padding-inline-start: 20px;
  }
  .plain li {
    margin-bottom: 6px;
  }
  .code {
    background: var(--panel);
    border-radius: var(--r-m);
    padding: 10px 14px;
    margin: 0 0 10px;
    /* Wraps instead of scrolling: no hidden part at 200 % zoom. */
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .trouble {
    margin: 0 0 16px;
  }
  .trouble dt {
    font-weight: 500;
    margin-top: 14px;
  }
  .trouble dt:first-child {
    margin-top: 0;
  }
  .trouble dd {
    margin: 4px 0 0;
    color: var(--muted);
  }
</style>
