<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";
  import { artworkDemand } from "../../utils/artwork-demand";
  import { t, language } from "../../i18n";
  import { refreshSteamDetailsOnOpen, steamDetails } from "../../stores/steam-details";
  import { createArtworkWork } from "../../services/artwork-work";
  import { refreshSteamImagesOnOpen } from "../../services/steam-details";
  import { keepArtColorFor, publishArtColor } from "../../stores/game-accent";
  import { appInfo } from "../../stores/app-info";
  import { ensureProtonDb, protonDb } from "../../stores/protondb";
  import ArtworkViewer from "./ArtworkViewer.svelte";
  import SteamMetadata from "./SteamMetadata.svelte";
  import SteamArtwork from "./SteamArtwork.svelte";
  import SystemRequirements from "./SystemRequirements.svelte";
  import GameLinks from "./GameLinks.svelte";
  import ProtonDbPanel from "./ProtonDbPanel.svelte";
  import { gameLinks } from "./game-links";
  import { badgeTier } from "./protondb";
  import { markStartupCover } from "../../utils/startup-metrics";

  // The page layout shared by store and library games: hero artwork with the page actions,
  // the Steam description and the side panels.
  let {
    steamAppId,
    name,
    launching = false,
    artworkGameId = null,
    customBannerUrl = null,
    customIconUrl = null,
    thunderstoreCommunity = null,
    notices,
    actions,
    sidebar,
  }: {
    steamAppId: number | null;
    name: string;
    launching?: boolean;
    // The library game whose custom banner and icon replace the Steam artwork.
    artworkGameId?: string | null;
    customBannerUrl?: string | null;
    customIconUrl?: string | null;
    thunderstoreCommunity?: string | null;
    // Shown in the top padding of the hero, over the artwork.
    notices?: Snippet;
    actions: Snippet;
    sidebar?: Snippet;
  } = $props();

  const demand = artworkDemand();
  const detailsState = $derived(steamAppId === null ? null : ($steamDetails[steamAppId] ?? null));
  const details = $derived(detailsState?.details ?? null);
  const linux = $derived($appInfo.data.platform === "linux");
  const protonState = $derived(steamAppId === null || !linux ? null : ($protonDb[steamAppId] ?? null));
  const usefulLinks = $derived(gameLinks({ steamAppId, thunderstoreCommunity, linux }));
  const protonUrl = $derived(usefulLinks.find((link) => link.kind === "protondb")?.url ?? null);
  const artworkKey = $derived(customBannerUrl !== null ? `custom:${artworkGameId}` : steamAppId !== null ? `steam:${steamAppId}` : null);
  let artworkOpen = $state(false);

  $effect(() => {
    if (linux && steamAppId !== null) void ensureProtonDb(steamAppId);
  });

  $effect(() => {
    void $language;
    if (steamAppId === null || !demand()) return;
    const work = createArtworkWork("visible");
    void refreshSteamDetailsOnOpen(steamAppId, work).catch(() => undefined);
    void refreshSteamImagesOnOpen(steamAppId, work).catch(() => undefined);
    return work.release;
  });

  $effect(() => { keepArtColorFor(artworkKey); });
  onDestroy(() => keepArtColorFor(null));
</script>

<div class="relative isolate flex min-h-full flex-col gap-4">
  <section class="relative isolate z-20 flex w-full flex-col justify-end rounded-panel has-[.missing-artwork]:aspect-auto has-[.missing-artwork]:min-h-44 {artworkKey === null ? 'min-h-44' : 'aspect-[1920/620] min-h-80 max-h-[55dvh]'}">
    <div class="absolute inset-0 overflow-hidden rounded-panel bg-legio-fill {launching ? 'legio-cover-launching' : ''}">
      {#if customBannerUrl !== null}
        <img src={customBannerUrl} alt={t("Banner personalizzato di {0}", $language, [name])} class="absolute inset-0 size-full object-cover" onload={(event) => {
          const image = event.currentTarget as HTMLImageElement;
          markStartupCover(image);
          publishArtColor(`custom:${artworkGameId}`, artworkKey, image);
        }} />
      {:else if steamAppId !== null}
        <SteamArtwork
          {steamAppId}
          asset="hero"
          fallbackAsset="header"
          caption={false}
          class="absolute inset-0 size-full object-cover"
          onLoad={(image, appId) => publishArtColor(`steam:${appId}`, artworkKey, image)}
        >
          {#snippet placeholder(failed)}{@render backdrop(failed)}{/snippet}
        </SteamArtwork>
      {:else}
        {@render backdrop()}
      {/if}
    </div>
    {#if details !== null && customBannerUrl === null}
      <button type="button" class="absolute inset-0 z-0 cursor-zoom-in" aria-label={t("Ingrandisci copertina", $language)} onclick={() => (artworkOpen = true)}></button>
    {/if}
    <div class="pointer-events-none absolute inset-x-2 top-2 z-10 flex gap-2 *:pointer-events-auto">{@render notices?.()}</div>
    <div class="pointer-events-none group relative z-10 flex items-end gap-4 p-4 pt-14">
      <div class="pointer-events-auto flex min-w-0 max-w-full flex-col gap-2">
        <!-- Narrowing takes width from the logo, then the picker (the flex-1 child), then the play
             control, which ignores its own shrink-0. The picker keeps at least thumbnail and chevron. -->
        <div class="flex min-w-0 max-w-full items-end justify-start gap-2 [&>.flex-1]:min-w-26 [&>.flex-1]:basis-36 [&>button]:shrink-0 [&>div:not(.flex-1)]:shrink-999">
          {@render actions()}
        </div>
      </div>
      <!-- The update or reinstall segment (w-40) cannot shrink: beside the icon buttons the logo
           goes below its usual minimum by what the row is short of. A name with no room left is
           only read out; the title bar still shows it. -->
      <h2 class="pointer-events-none flex min-h-12 min-w-(--floor) flex-1 basis-0 [overflow-wrap:anywhere] {artworkKey === null ? '' : 'h-30 has-[>span]:h-auto has-[>span]:min-h-30'} items-end justify-end text-2xl [--floor:8rem] has-[>span]:[--floor:12rem] group-has-[.w-40]:group-has-[div.flex-1~button]:min-w-[clamp(2rem,calc(100%-41rem),var(--floor))] @container max-2xl:text-lg font-semibold leading-tight text-white">
        {#if customIconUrl !== null}
          <img src={customIconUrl} alt={t("Icona personalizzata di {0}", $language, [name])} class="size-full object-contain object-bottom-right rtl:object-bottom-left" />
        {:else if steamAppId !== null}
          <SteamArtwork {steamAppId} asset="logo" caption={false} alt={t("Logo di {0}", $language, [name])} class="size-full object-contain object-bottom-right rtl:object-bottom-left">
            {#snippet placeholder()}{@render nameText()}{/snippet}
          </SteamArtwork>
        {:else}
          {@render nameText()}
        {/if}
      </h2>
    </div>
  </section>

  <div class="grid flex-1 gap-4 xl:grid-cols-[minmax(0,1fr)_22rem]">
    <div class="flex min-w-0 flex-col gap-4">
      {#if steamAppId !== null}<SteamMetadata {steamAppId} />{/if}
    </div>
    <div class="flex min-w-0 flex-col gap-4">
      {#if protonUrl !== null && (protonState?.status === "loading" || protonState?.status === "ready" || protonState?.status === "empty")}
        <ProtonDbPanel summary={protonState.summary} loading={protonState.status === "loading"} url={protonUrl} />
      {/if}
      <SystemRequirements
        requirements={details?.systemRequirements ?? null}
        loading={detailsState?.status === "loading"}
        failed={detailsState?.status === "error"}
        hasSteamAppId={steamAppId !== null}
      />
      <GameLinks links={usefulLinks} rating={badgeTier(protonState?.summary ?? null)} />
      {@render sidebar?.()}
    </div>
  </div>
</div>

{#if artworkOpen && details !== null && steamAppId !== null}
  <ArtworkViewer
    {steamAppId}
    asset="hero"
    fallbackAsset="header"
    alt={t("Copertina di {0}", $language, [name])}
    onClose={() => (artworkOpen = false)}
  />
{/if}

{#snippet nameText()}
  <span class="block max-w-full rounded-control bg-black/75 px-3 py-1.5 text-end text-white @max-[5rem]:sr-only">{name}</span>
{/snippet}

{#snippet backdrop(failed = false)}
  <div
    class:missing-artwork={failed}
    class="size-full bg-gradient-to-br from-zinc-700 to-zinc-900 light:from-zinc-300 light:to-zinc-100"
    aria-hidden="true"
  ></div>
{/snippet}
