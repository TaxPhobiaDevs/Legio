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

<!-- Brightness instead of opacity when disabled, so the reason stays readable over artwork.
     Beside Play, narrow windows drop the icon and wrap the reason to leave room for the logo. -->
<button
  type="button"
  {disabled}
  onclick={onClick}
  class="relative flex h-control-hero shrink-0 items-center justify-center gap-2 overflow-hidden bg-legio-download px-2 text-white transition-[background-color,filter] duration-(--legio-motion-fast) hover:bg-legio-download-hover focus-visible:z-10 disabled:cursor-not-allowed disabled:brightness-60 disabled:hover:bg-legio-download {alone ? 'w-full rounded-card' : 'w-28 rounded-e-card max-[1100px]:[&>svg]:hidden min-[1100px]:w-40'}"
>
  {@render icon?.()}
  <span class="flex min-w-0 flex-col items-center leading-tight tabular-nums">
    <span class="max-w-full truncate text-base font-bold {alone ? '' : 'max-[1100px]:text-sm'}">{title}</span>
    {#if detail !== ""}<span class="max-w-full truncate text-xs font-medium text-white/90 {alone ? '' : 'max-[1100px]:text-center max-[1100px]:whitespace-normal'}">{detail}</span>{/if}
  </span>
  {@render children?.()}
</button>
