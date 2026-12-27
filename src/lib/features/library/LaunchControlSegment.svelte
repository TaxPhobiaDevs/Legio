<script lang="ts">
  import type { Snippet } from "svelte";

  // The last segment of the hero play control. Without a play button it is the whole control.
  let {
    title,
    detail = "",
    disabled = false,
    alone = false,
    onClick,
    icon,
    children,
  }: {
    title: string;
    detail?: string;
    disabled?: boolean;
    alone?: boolean;
    onClick: () => void;
    icon?: Snippet;
    children?: Snippet;
  } = $props();
</script>

<!-- Brightness instead of opacity when disabled, so the reason stays readable over artwork. -->
<button
  type="button"
  {disabled}
  onclick={onClick}
  class="relative flex h-control-hero shrink-0 items-center justify-center gap-2 overflow-hidden bg-legio-download px-2 text-white transition-[background-color,filter] duration-(--legio-motion-fast) hover:bg-legio-download-hover focus-visible:z-10 disabled:cursor-not-allowed disabled:brightness-60 disabled:hover:bg-legio-download {alone ? 'w-full rounded-card' : 'w-40 rounded-e-card'}"
>
  {@render icon?.()}
  <span class="flex min-w-0 flex-col items-center leading-tight tabular-nums">
    <span class="max-w-full truncate text-base font-bold">{title}</span>
    {#if detail !== ""}<span class="max-w-full truncate text-xs font-medium text-white/90">{detail}</span>{/if}
  </span>
  {@render children?.()}
</button>
