<script lang="ts">
  import type { NotificationTone } from "../../stores/notifications";
  import Spinner from "./Spinner.svelte";
  import { drawIcon, popIcon } from "./toast-motion";

  let { tone, running = false }: { tone: NotificationTone; running?: boolean } = $props();

  // The Lucide shapes of notice-tones, split so the mark is drawn after its outline.
  const circle = "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0Z";
  const shapes: Record<NotificationTone, { outline: string; mark: string[] }> = {
    info: { outline: circle, mark: ["M12 16v-4", "M12 8h.01"] },
    success: { outline: circle, mark: ["m8.5 12.5 2.5 2.5 4.75-5.5"] },
    warning: {
      outline: "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3",
      mark: ["M12 9v4", "M12 17h.01"],
    },
    error: { outline: circle, mark: ["M12 8v4", "M12 16h.01"] },
  };
</script>

<span class="flex size-5 items-center justify-center" aria-hidden="true">
  {#if running}
    <Spinner />
  {:else}
    {#key tone}
      <svg viewBox="0 0 24 24" class="size-5 overflow-visible" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        <path in:popIcon|global class="origin-center" d={shapes[tone].outline} fill="currentColor" fill-opacity="0.15" />
        {#each shapes[tone].mark as mark, step (mark)}
          <path in:drawIcon|global={{ step }} d={mark} pathLength="1" />
        {/each}
      </svg>
    {/key}
  {/if}
</span>
