// Once an account is deleted, its patches leave this device too.
import type { AccountPatch } from '../../account/client.ts';
import { stage } from '../boot/pixi.ts';
import { changed } from '../model/autosave.ts';
import { filterMyPatches, isCopyOf } from '../patchFiles/myPatches.ts';
import { scene } from '../scene/scene.ts';

export function emptyStage(): void {
  scene.ResetScene();
  changed();
  stage.redraw();
}

export function forgetCopies(deleted: AccountPatch[]): void {
  filterMyPatches(
    (mine) => !deleted.some(({ id, title }) => isCopyOf(mine, { id, title: title || 'Untitled' })),
  );
}
