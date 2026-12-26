<script lang="ts">
  import { showToast } from "../../stores/toast";
  import { t, language } from "../../i18n";
  import { onMount } from "svelte";
  import type { Game } from "../../services/local-state";
  import { getGameStartSteam, setGameStartSteam } from "../../services/game-settings";
  import { toMessage } from "../../utils/errors";
  import Panel from "../../components/ui/Panel.svelte";
  import ToggleSetting from "../../components/ui/ToggleSetting.svelte";
  import StateBlock from "../../components/ui/StateBlock.svelte";

  let { game }: { game: Game } = $props();

  let enabled = $state(true);
  let loading = $state(true);
  let pending = $state(false);
  let failed = $state(false);

  onMount(load);

  function load(): void {
    loading = true;
    failed = false;
    void getGameStartSteam(game.id)
      .then((value) => { enabled = value; })
      .catch((cause) => { failed = true; showToast(toMessage(cause), "error"); })
      .finally(() => { loading = false; });
  }

  async function change(value: boolean): Promise<void> {
    const previous = enabled;
    enabled = value;
    pending = true;
    try {
      await setGameStartSteam(game.id, value);
    } catch (cause) {
      enabled = previous;
      showToast(toMessage(cause), "error");
    } finally {
      pending = false;
    }
  }
</script>

<Panel title={t("Steam", $language)}>
  {#if failed}
    <StateBlock status="error" errorMessage={t("Impossibile caricare le impostazioni di avvio.", $language)} onRetry={load} />
  {:else}
    <ToggleSetting label={t("Apri Steam prima del gioco", $language)} checked={enabled} defaultValue={true} disabled={loading || pending} onChange={(value) => void change(value)} />
  {/if}
  <p class="text-sm text-legio-fg-muted">{t("Legio avvia Steam e attende l'accesso all'account prima di aprire il gioco.", $language)}</p>

</Panel>
