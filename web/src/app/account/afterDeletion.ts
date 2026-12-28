// Once an account is deleted, its patches leave this device too.
import type { AccountPatch } from '../../account/client.ts';
import { saveLocal } from '../../patch/share.ts';
import { juce } from '../boot/page.ts';
import { stage } from '../boot/pixi.ts';
import { changed } from '../model/autosave.ts';
import { toPatch } from '../model/toPatch.ts';
import { filterMyPatches } from '../patchFiles/myPatches.ts';
import { scene } from '../scene/scene.ts';

export function emptyStage(): void {
  scene.ResetScene();
  changed();
  if (!juce) saveLocal(toPatch());
  stage.redraw();
}

/** By link only: a file saved under the same name is not the account's. */
export function forgetCopies(deleted: AccountPatch[]): void {
  const ids = new Set(deleted.map((patch) => patch.id));
  filterMyPatches((mine) => !mine.id || !ids.has(mine.id));
}
