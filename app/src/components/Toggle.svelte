<script lang="ts">
  // On/off switch (role="switch"). The visible label is given by the row via
  // aria-labelledby or `label`.
  let {
    checked,
    onchange,
    disabled = false,
    label,
    labelledby,
  }: { checked: boolean; onchange: (v: boolean) => void; disabled?: boolean; label?: string; labelledby?: string } = $props();
</script>

<button
  type="button"
  class="switch"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  aria-labelledby={labelledby}
  {disabled}
  onclick={() => onchange(!checked)}
></button>
