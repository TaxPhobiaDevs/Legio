import type { DownloadJob } from "../../services/downloads";
import type { InstalledRelease } from "../../services/game-updates";
import type { InstalledSource, ReleaseLinks, SourceEntry } from "../../services/legio-source";
import type { Game } from "../../services/local-state";
import type { ReleaseOption } from "../library/ReleasePicker.svelte";
import { releaseLinksFor, sourceNameFor, sourceReleaseId, type SourceReleaseStatus } from "./source-status";

export function storeReleaseOptions(
  releases: SourceReleaseStatus[],
  links: ReleaseLinks[] | null,
  sources: InstalledSource[],
  versionLabel: (version: string) => string,
): ReleaseOption[] {
  return releases.map((release) => ({
    id: sourceReleaseId(release.entry),
    name: release.entry.name,
    sourceName: sourceNameFor(release.entry, sources),
    subtitle: versionLabel(release.entry.release.version),
    sizeBytes: releaseLinksFor(release.entry, links ?? [])?.sizeBytes ?? release.entry.download.sizeBytes ?? null,
    availability: release.availability,
  }));
}

// The library game installed from exactly this release, or the most recently played of several.
export function installedGameFor(
  entry: SourceEntry,
  installs: readonly InstalledRelease[],
  games: readonly Game[],
  playtime: ReadonlyMap<string, { lastPlayedAt: number | null }>,
): Game | null {
  if (!entry.sourceId || !entry.id) return null;
  const gameIds = new Set(installs
    .filter((install) => install.sourceId === entry.sourceId && install.entryId === entry.id && install.installedVersion === entry.release.version)
    .map((install) => install.gameId));
  const lastPlayed = (game: Game): number => playtime.get(game.id)?.lastPlayedAt ?? 0;
  return games
    .filter((game) => gameIds.has(game.id) && game.steamAppId === entry.steamAppId)
    .reduce<Game | null>((best, game) => (best === null || lastPlayed(game) > lastPlayed(best) ? game : best), null);
}

// The unfinished download of a release. Jobs that record their source entry match by it,
// older jobs by download URL and version.
export function activeReleaseJob(jobs: readonly DownloadJob[], steamAppId: number, entry: SourceEntry): DownloadJob | null {
  return jobs.find((job) => {
    if (job.steamAppId !== steamAppId || job.status === "installed" || job.status === "cancelled") return false;
    if (job.sourceId && job.sourceEntryId) return job.sourceId === entry.sourceId && job.sourceEntryId === entry.id;
    return job.url === entry.download.url && job.releaseVersion === entry.release.version;
  }) ?? null;
}
