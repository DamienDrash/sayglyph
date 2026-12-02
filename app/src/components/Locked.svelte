<script lang="ts">
  // "Managed by your organisation" marker for policy-locked settings.
  import { Lock } from "../lib/icons";
  import { t } from "../lib/i18n.svelte";
</script>

<span class="locked"><Lock size={13} aria-hidden="true" />{t("common.managed")}</span>
