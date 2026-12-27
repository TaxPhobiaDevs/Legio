import { listInstalledReleases, type InstalledRelease } from "../services/game-updates";
import { createResource } from "./resource";
import { notifyResourceErrors } from "./resource-notifications";

// Null until the first read completes.
export const installedReleases = createResource<InstalledRelease[] | null>(null, listInstalledReleases);

notifyResourceErrors(installedReleases, "Impossibile leggere le versioni installate.");
