<script lang="ts">
  let { name, size = 17 }: { name: "run" | "folder" | "external" | "more" | "grip" | "settings"; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if name === "run"}
    <path d="m9 5 11 7-11 7z" />
  {:else if name === "folder"}
    <path d="M3 17V6a1 1 0 0 1 1-1h5l2 2h8a1 1 0 0 1 1 1v2M3 17l3-6h15l-3 7H4a1 1 0 0 1-1-1Z" />
  {:else if name === "external"}
    <path d="M14 4h6v6m0-6-9 9m6 0v6H5V7h6" />
  {:else if name === "settings"}
    <path d="M4 7h16M4 12h16M4 17h16M8 5v4m8 1v4m-6 1v4" />
  {:else if name === "more"}
    <path d="M5 12h.01m6.99 0h.01m6.99 0h.01" stroke-width="3" />
  {:else}
    <path d="M9 6h.01m5.99 0h.01M9 12h.01m5.99 0h.01M9 18h.01m5.99 0h.01" stroke-width="2.9" />
  {/if}
</svg>