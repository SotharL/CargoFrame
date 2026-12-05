// Which guide is showing, and where it is. The page of the step is opened by Guide.svelte.
import { tourById, type Tour } from './tours';

export const guide = $state<{ tour: Tour | null; index: number }>({ tour: null, index: 0 });

/** Start a guide: from its first step (the Guides menu), or from a later one (a connection's
 *  Guide button, past the step that adds it). */
export function startTour(id: string, from = 0): void {
  const tour = tourById(id);
  if (!tour) return;
  guide.tour = tour;
  guide.index = Math.min(Math.max(0, from), tour.steps.length - 1);
}

export function stopTour(): void {
  guide.tour = null;
  guide.index = 0;
}
