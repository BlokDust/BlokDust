// Insert: new blocks follow the pointer until a click (or a drag on touch) puts them down.
import { stage } from '../boot/pixi.ts';
import { moveBlock, removeBlock } from './deleteBlocks.ts';
import { pushUndo, uidsOf, undoStack } from './undoSteps.ts';
import { labelsChanged } from '../labels/labels.ts';
import { labels, model, selectedLabels } from '../model/patchModel.ts';

/** Browser-test hooks. */
declare global {
  interface Window {
    __bd_placing: () => { ids: number[]; touch: boolean } | null;
  }
}

export let placing: {
  ids: number[];
  labels: string[];
  at: { x: number; y: number };
  touch: boolean;
  grabbed?: boolean;
} | null = null;

export let lastPointer: { x: number; y: number } | null = null;

export let lastPointerType = 'mouse';

export function startPlacing(
  ids: number[],
  touch: boolean,
  at: { x: number; y: number },
  labelIds: string[] = [],
): void {
  if (!ids.length && !labelIds.length) return;
  placing = { ids, labels: labelIds, at: { x: Math.round(at.x), y: Math.round(at.y) }, touch };
  stage.placing = new Set(ids);
  for (const id of ids) stage.toFront(id);
  for (const id of labelIds) selectedLabels.add(id);
  pushUndo({ kind: 'add', uids: uidsOf(ids), ...(labelIds.length ? { labels: labelIds } : {}) });
  stage.redraw();
}

/** Move the placed blocks with the pointer, a whole grid cell at a time, as a drag does. */
export function placeAt(gx: number, gy: number): void {
  if (!placing) return;
  const x = Math.round(gx),
    y = Math.round(gy),
    dx = x - placing.at.x,
    dy = y - placing.at.y;
  if (!dx && !dy) return;
  for (const id of placing.ids) {
    const b = model.get(id);
    if (b) moveBlock(id, b.x + dx, b.y + dy);
  }
  for (const label of labels)
    if (placing.labels.includes(label.id)) {
      label.x += dx;
      label.y += dy;
    }
  placing.at = { x, y };
  stage.redraw();
}

export function endPlacing(cancel: boolean): void {
  if (!placing) return;
  const placed = new Set(placing.labels);
  if (cancel) {
    const uids = new Set(placing.ids.map((id) => model.get(id)?.uid));
    for (const id of placing.ids) removeBlock(id);
    for (let i = labels.length - 1; i >= 0; i--) if (placed.has(labels[i].id)) labels.splice(i, 1);
    const top = undoStack.at(-1);
    if (top?.kind === 'add' && top.uids.every((uid) => uids.has(uid))) undoStack.pop();
  }
  for (const id of placed) selectedLabels.delete(id);
  if (placed.size) labelsChanged();
  placing = null;
  stage.placing = new Set();
  stage.redraw();
}

export function setLastPointerType<Value extends typeof lastPointerType>(value: Value): Value {
  lastPointerType = value;
  return value;
}

export function setLastPointer<Value extends typeof lastPointer>(value: Value): Value {
  lastPointer = value;
  return value;
}

export function init(): void {
  window.__bd_placing = () => placing && { ids: [...placing.ids], touch: placing.touch };
}
