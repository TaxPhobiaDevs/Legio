<script lang="ts">
  import type { Snippet } from "svelte";
  import { t, language } from "../../i18n";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";

  let { failed, message, detail = null, onRetry, overlay = false, class: className = "", children }: {
    failed: boolean;
    message: string;
    detail?: string | null;
    onRetry: () => void;
    // Stands out over artwork.
    overlay?: boolean;
    class?: string;
    // Content the failure stands in for. It keeps its room, so nothing around it moves.
    children?: Snippet;
  } = $props();
</script>

{#snippet line()}
  <div class="flex min-w-0 max-w-full items-center gap-2 {overlay ? 'w-fit rounded-control bg-black/75 px-3 py-1.5 text-sm text-white' : ''} {children ? '' : className}">
    <Icon name="warning" size="sm" class="shrink-0 {overlay ? '' : 'text-legio-warning'}" />
    <span class="min-w-0 truncate" title={detail === null ? message : `${message}\n${detail}`}>{message}</span>
    <Button label={t("Riprova", $language)} variant="link" size="sm" class="shrink-0 {overlay ? 'text-white!' : ''}" onClick={onRetry} />
  </div>
{/snippet}

{#if children}
  <div class="relative {className}">
    <div class:invisible={failed}>{@render children()}</div>
    {#if failed}<div class="absolute inset-0 flex items-center">{@render line()}</div>{/if}
  </div>
{:else if failed}
  {@render line()}
{/if}
