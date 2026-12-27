<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Readable } from "svelte/store";
  import type { LoadState } from "../../stores/resource";
  import RetryLine from "./RetryLine.svelte";

  type Resource = Readable<LoadState<unknown>> & { reload: () => Promise<void> };

  let { resource, message, overlay = false, class: className = "text-sm text-legio-fg-muted", children }: {
    resource: Resource;
    message: string;
    overlay?: boolean;
    class?: string;
    children?: Snippet;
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

<RetryLine failed={failure !== null} {message} detail={failure} onRetry={() => void resource.reload()} {overlay} class={className} {children} />
