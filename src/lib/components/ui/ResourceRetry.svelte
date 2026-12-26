<script lang="ts">
  import type { Readable } from "svelte/store";
  import { t, language } from "../../i18n";
  import type { LoadState } from "../../stores/resource";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";

  type Resource = Readable<LoadState<unknown>> & { reload: () => Promise<void> };

  let { resource, message, overlay = false, class: className = "" }: {
    resource: Resource;
    message: string;
    // Stands out over artwork.
    overlay?: boolean;
    class?: string;
  } = $props();

  let failure = $state<string | null>(null);

  // The error stays during a reload, so a polled resource does not flicker.
  $effect(() => {
    failure = null;
    return resource.subscribe(({ status, error }) => {
      if (status !== "loading") failure = error;
    });
  });
</script>

{#if failure !== null}
  <div class="flex min-w-0 max-w-full items-center gap-2 text-sm {overlay ? 'w-fit rounded-control bg-black/75 px-3 py-1.5 text-white' : 'text-legio-fg-muted'} {className}">
    <Icon name="warning" size="sm" class="shrink-0 {overlay ? '' : 'text-legio-warning'}" />
    <span class="min-w-0 truncate" title={failure}>{message}</span>
    <Button label={t("Riprova", $language)} variant="link" size="sm" class="shrink-0 {overlay ? 'text-white!' : ''}" onClick={() => void resource.reload()} />
  </div>
{/if}
