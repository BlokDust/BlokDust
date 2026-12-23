// The sample search: v1's SoundcloudPanel as one scrolling list that loads more near its end.
// A row plays the start of its sound; its ∨ loads it. UPLOAD FILE takes the user's own.
import type { FoundTrack, V1Block } from '../blocks/v1Block.ts';
import { drawUploadLink } from '../patches/icons.ts';
import { Device } from '../ported/Device';
import { SoundcloudPanel } from '../ported/UI/SoundcloudPanel';
import { App } from '../shim.ts';
import type { SceneHost } from './sceneHost.ts';

interface Point {
  x: number;
  y: number;
}
/** [state (0 idle, 1 waiting for audio, 2 playing), seconds, ticket] (the engine's preview). */
export type PreviewHeard = [number, number, number];

const IDLE = 0,
  PLAYING = 2;
const PREVIEW_SECONDS = 10;
const PHONE_RULE = 100,
  PHONE_FOOT = 30;
const UPLOAD_LABEL = 'UPLOAD FILE';

interface Copy {
  searchLine: string;
  randomLine: string;
  noResults: string;
}

export class SamplePanel extends SoundcloudPanel {
  private press: { y: number; scroll: number; moved: boolean; row: number; load: boolean } | null =
    null;
  private previewing: { ticket: number; soundId: number; duration: number } | null = null;
  private heard: PreviewHeard = [IDLE, 0, 0];
  private roll = {
    close: false,
    search: false,
    random: false,
    upload: false,
    row: -1,
    load: false,
  };

  private get host(): SceneHost {
    return App.MainScene.host;
  }
  private get block(): V1Block | undefined {
    return (this as unknown as { _SelectedBlock?: V1Block })._SelectedBlock;
  }
  private get copy(): Copy {
    return (this as unknown as { _CopyJson: Copy })._CopyJson;
  }
  private get results(): FoundTrack[] {
    return this.block?.SearchResults ?? [];
  }
  private get scroll(): number {
    return this.block?.ResultsScroll ?? 0;
  }
  private set scroll(value: number) {
    if (this.block) this.block.ResultsScroll = value;
  }

  // ---- layout (device px, from v1's units) ----
  private get mobile(): boolean {
    return App.Metrics.Device === Device.mobile;
  }
  private get centerY(): number {
    return this.OffsetY + App.Height * 0.5;
  }
  private get margin(): number {
    return App.Width * 0.5 - 210 * App.Unit;
  }
  private get pageW(): number {
    return 420 * App.Unit;
  }
  /** The rule under the search field: v1's place on a computer, near the top on a phone. */
  private get ruleY(): number {
    return this.mobile ? this.OffsetY + PHONE_RULE * App.Unit : this.centerY - 110 * App.Unit;
  }
  /** RANDOMISE and UPLOAD FILE's baseline: v1's on a computer, the screen's foot on a phone. */
  private get footY(): number {
    return this.mobile
      ? this.OffsetY + App.Height - PHONE_FOOT * App.Unit
      : this.centerY + 160 * App.Unit;
  }
  private get rowH(): number {
    return (this.mobile ? 48 : 40) * App.Unit;
  }
  private get rowBase(): number {
    return (this.mobile ? 35 : 28) * App.Unit;
  }
  private get rowGap(): number {
    return (this.mobile ? 13 : 10) * App.Unit;
  }
  private get rowFont(): string {
    return this.mobile ? App.Metrics.TxtItalic3 : App.Metrics.TxtItalic;
  }
  private get listTop(): number {
    return this.ruleY + 12 * App.Unit;
  }
  private get listBottom(): number {
    return this.footY - 30 * App.Unit;
  }
  private rowTop(row: number): number {
    return this.listTop + row * this.rowH - this.scroll;
  }
  private get loadingMore(): boolean {
    return !!this.block?.Searching && this.results.length > 0;
  }
  private get maxScroll(): number {
    const rows = this.results.length + (this.block?.SearchMore || this.loadingMore ? 1 : 0);
    return Math.max(0, rows * this.rowH + 10 * App.Unit - (this.listBottom - this.listTop));
  }
  private textW(text: string, font = App.Metrics.TxtMid): number {
    this.Ctx.font = font;
    return this.Ctx.measureText(text).width;
  }
  private closeAt(): Point {
    const unit = App.Unit;
    return this.mobile
      ? { x: App.Width * 0.5 + 202.5 * unit, y: this.ruleY - 60 * unit }
      : { x: App.Width * 0.5 + 230 * unit, y: this.ruleY - 40 * unit };
  }
  /** The search field's top, in v1 units above the panel's centre (v1: 152). */
  private get searchLift(): number {
    return (this.centerY - this.OffsetY - (this.ruleY - this.OffsetY - 42 * App.Unit)) / App.Unit;
  }

  /** Something on the panel moves: a search, a preview loading or playing. */
  get animating(): boolean {
    return !!this.block?.Searching || !!this.previewing;
  }

  // ---- preview ----
  /** The engine's preview, from each snapshot; true when a preview just ended (redraw its row). */
  hear(heard: PreviewHeard): boolean {
    this.heard = heard;
    if (this.previewing?.ticket !== heard[2] || heard[0] !== IDLE) return false;
    this.previewing = null;
    return true;
  }
  private rowPreview(track: FoundTrack): { loading: boolean; fraction: number } | null {
    const previewing = this.previewing;
    if (previewing?.soundId !== track.Sound.id) return null;
    const [state, seconds, ticket] = this.heard;
    if (ticket !== previewing.ticket || state !== PLAYING) return { loading: true, fraction: 0 };
    const length = Math.min(PREVIEW_SECONDS, previewing.duration || PREVIEW_SECONDS);
    return { loading: false, fraction: Math.min(1, seconds / length) };
  }
  private togglePreview(track: FoundTrack): void {
    if (this.previewing?.soundId === track.Sound.id) {
      this.stopPreview();
      return;
    }
    const ticket = this.host.previewSound(track.Sound);
    this.previewing = ticket
      ? { ticket, soundId: track.Sound.id, duration: track.Sound.duration }
      : null;
  }
  private stopPreview(): void {
    if (!this.previewing) return;
    this.previewing = null;
    this.host.stopPreview();
  }

  // ---- v1's panel ----
  OpenPanel(): void {
    this.previewing = null;
    this.press = null;
    super.OpenPanel();
  }
  ClosePanel(): void {
    this.stopPreview();
    super.ClosePanel();
  }
  Submit(): void {
    this.stopPreview();
    super.Submit();
  }
  private randomise(): void {
    const block = this.block;
    if (!block) return;
    this.stopPreview();
    block.Search(this.RandomSearch(block));
  }
  StyleDom(
    element: HTMLElement,
    width: number,
    height: number,
    x: number,
    y: number,
    xOffset: number,
    font: string,
  ): void {
    super.StyleDom(
      element,
      width,
      height,
      x,
      element === this.SearchInputContainer ? this.searchLift : y,
      xOffset,
      font,
    );
  }
  TweenDom(element: HTMLElement, value: number, mode: string, position: number, offset: number) {
    super.TweenDom(
      element,
      value,
      mode,
      mode === 'y' && element === this.SearchInputContainer ? this.searchLift : position,
      offset,
    );
  }

  /** Scroll the list by `dy` device px; near its end, the next page loads. */
  scrollBy(dy: number): void {
    this.scroll = Math.max(0, Math.min(this.maxScroll, this.scroll + dy));
    const block = this.block;
    if (block?.SearchMore && !block.Searching && this.scroll > this.maxScroll - 120 * App.Unit)
      block.SearchNext();
  }
  Wheel(event: WheelEvent): void {
    this.scrollBy(event.deltaMode === 1 ? event.deltaY * 16 : event.deltaY);
  }

  /** UPLOAD FILE's box, device px. */
  uploadRect(): { x: number; y: number; w: number; h: number; label: string } {
    const unit = App.Unit,
      width = this.textW(UPLOAD_LABEL);
    return {
      x: App.Width * 0.5 - width * 0.5 - 5 * unit,
      y: this.footY - 24 * unit,
      w: width + 10 * unit,
      h: 46 * unit,
      label: UPLOAD_LABEL,
    };
  }
  /** Where to press row `row` (as scrolled) to preview it and to load it, device px. */
  rowPoints(row: number): { y: number; preview: number; load: number } {
    return {
      y: this.rowTop(row) + this.rowH * 0.5,
      preview: this.margin + this.pageW * 0.5,
      load: this.margin + this.pageW - 20 * App.Unit,
    };
  }
  /** How many whole rows the list shows at once. */
  get visibleRows(): number {
    return Math.floor((this.listBottom - this.listTop) / this.rowH);
  }

  // ---- input ----
  HitTests(point: Point): void {
    const unit = App.Unit,
      half = App.Width * 0.5,
      rule = this.ruleY,
      foot = this.footY,
      inside = (x: number, y: number, width: number, height: number) =>
        point.x >= x && point.x <= x + width && point.y >= y && point.y <= y + height;
    const searchW = this.textW(this.copy.searchLine.toUpperCase()),
      randomW = this.textW(this.copy.randomLine.toUpperCase()),
      upload = this.uploadRect(),
      close = this.closeAt();
    this.roll.close = inside(close.x - 20 * unit, close.y - 20 * unit, 40 * unit, 40 * unit);
    this.roll.search = inside(
      half + 200 * unit - searchW,
      rule - 40 * unit,
      searchW + 10 * unit,
      40 * unit,
    );
    this.roll.random = inside(
      half + 205 * unit - randomW,
      foot - 24 * unit,
      randomW + 10 * unit,
      40 * unit,
    );
    this.roll.upload = inside(upload.x, upload.y, upload.w, upload.h);
    this.roll.row = -1;
    this.roll.load = false;
    const inList =
      point.y > rule + unit &&
      point.y < this.listBottom &&
      point.x >= this.margin - 5 * unit &&
      point.x <= this.margin + this.pageW + 5 * unit;
    if (!inList) return;
    const row = Math.floor((point.y - this.rowTop(0)) / this.rowH);
    if (row < 0 || row >= this.results.length) return;
    this.roll.row = row;
    this.roll.load = point.x > this.margin + this.pageW - 45 * unit;
  }
  MouseDown(point: Point): void {
    this.HitTests(point);
    const roll = this.roll,
      block = this.block;
    if (roll.close) this.ClosePanel();
    else if (roll.search) this.Submit();
    else if (roll.random) this.randomise();
    else if (roll.upload) {
      this.stopPreview();
      this.ClosePanel();
      if (block) this.host.loadSample(block.Id);
    } else
      this.press = {
        y: point.y,
        scroll: this.scroll,
        moved: false,
        row: roll.row,
        load: roll.load,
      };
  }
  MouseMove(point: Point): void {
    const press = this.press;
    if (press) {
      if (Math.abs(point.y - press.y) > 6 * App.Unit) press.moved = true;
      if (press.moved) {
        this.scroll = press.scroll;
        this.scrollBy(press.y - point.y);
      }
    }
    this.HitTests(point);
  }
  MouseUp(_point?: Point): void {
    const press = this.press;
    this.press = null;
    if (!press || press.moved || press.row < 0) return;
    const track = this.results.at(press.row),
      block = this.block;
    if (!track || !block) return;
    if (press.load) {
      this.stopPreview();
      block.LoadTrack(track);
      this.ClosePanel();
    } else this.togglePreview(track);
  }

  // ---- drawing ----
  Draw(): void {
    if (!this.Open) return;
    const ctx = this.Ctx,
      unit = App.Unit,
      half = App.Width * 0.5,
      txt = App.Palette[App.ThemeManager.Txt];
    App.FillColor(ctx, App.Palette[2]);
    ctx.globalAlpha = 0.95;
    ctx.fillRect(0, this.OffsetY, App.Width, App.Height);
    ctx.globalAlpha = 1;
    ctx.lineWidth = 2;
    this.drawList();

    // TITLE RULE //
    App.StrokeColor(ctx, txt);
    ctx.beginPath();
    ctx.moveTo(this.margin, this.ruleY);
    ctx.lineTo(this.margin + this.pageW, this.ruleY);
    ctx.stroke();

    // SEARCH BUTTON //
    App.FillColor(ctx, txt);
    ctx.font = App.Metrics.TxtMid;
    ctx.textAlign = 'left';
    const search = this.copy.searchLine.toUpperCase(),
      searchW = ctx.measureText(search).width;
    ctx.fillText(search, half + 205 * unit - searchW, this.ruleY - 16 * unit);
    ctx.beginPath();
    ctx.moveTo(half + 210 * unit, this.ruleY - 30 * unit);
    ctx.lineTo(half + 200 * unit - searchW, this.ruleY - 30 * unit);
    ctx.lineTo(half + 200 * unit - searchW, this.ruleY - 10 * unit);
    ctx.lineTo(half + 210 * unit, this.ruleY - 10 * unit);
    ctx.closePath();
    ctx.stroke();

    // RANDOM BUTTON //
    const random = this.copy.randomLine.toUpperCase(),
      randomW = ctx.measureText(random).width;
    ctx.fillText(random, half + 210 * unit - randomW, this.footY);
    const rx = half + 210 * unit - randomW * 0.5;
    ctx.beginPath();
    ctx.moveTo(rx - 7.5 * unit, this.footY + 5 * unit);
    ctx.lineTo(rx - 2.5 * unit, this.footY + 10 * unit);
    ctx.lineTo(rx + 2.5 * unit, this.footY + 5 * unit);
    ctx.lineTo(rx + 7.5 * unit, this.footY + 10 * unit);
    ctx.stroke();

    // UPLOAD FILE //
    drawUploadLink(ctx, UPLOAD_LABEL, half, this.footY, this.roll.upload);

    // CLOSE BUTTON //
    const close = this.closeAt();
    App.StrokeColor(ctx, txt);
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.moveTo(close.x - 7.5 * unit, close.y + 7.5 * unit);
    ctx.lineTo(close.x + 7.5 * unit, close.y - 7.5 * unit);
    ctx.moveTo(close.x + 7.5 * unit, close.y + 7.5 * unit);
    ctx.lineTo(close.x - 7.5 * unit, close.y - 7.5 * unit);
    ctx.stroke();
  }

  private drawList(): void {
    const ctx = this.Ctx,
      unit = App.Unit,
      half = App.Width * 0.5,
      txt = App.Palette[App.ThemeManager.Txt],
      results = this.results,
      block = this.block,
      clipTop = this.ruleY + unit;
    ctx.save();
    ctx.beginPath();
    ctx.rect(this.margin - 5 * unit, clipTop, this.pageW + 15 * unit, this.listBottom - clipTop);
    ctx.clip();
    ctx.textAlign = 'left';
    for (let row = 0; row < results.length; row++) {
      const top = this.rowTop(row);
      if (top + this.rowH < clipTop || top > this.listBottom) continue;
      const track = results[row],
        preview = this.rowPreview(track);
      if (this.roll.row === row && !this.press?.moved) {
        App.FillColor(ctx, App.Palette[App.ThemeManager.MenuOrder[3]]);
        ctx.fillRect(this.margin - 5 * unit, top, this.pageW + 10 * unit, this.rowH);
        ctx.beginPath();
        ctx.moveTo(half, top + this.rowH + 5 * unit);
        ctx.lineTo(half - 10 * unit, top + this.rowH - 5 * unit);
        ctx.lineTo(half + 10 * unit, top + this.rowH - 5 * unit);
        ctx.closePath();
        ctx.fill();
      }
      if (preview && !preview.loading) {
        App.FillColor(ctx, App.Palette[1]);
        ctx.fillRect(
          this.margin - 5 * unit,
          top,
          (this.pageW + 10 * unit) * preview.fraction,
          this.rowH,
        );
      }
      if (row < results.length - 1 || block?.SearchMore) {
        App.StrokeColor(ctx, App.Palette[1]);
        ctx.beginPath();
        ctx.moveTo(this.margin, top + this.rowH);
        ctx.lineTo(this.margin + this.pageW, top + this.rowH);
        ctx.stroke();
      }
      App.FillColor(ctx, txt);
      ctx.font = this.rowFont;
      const base = top + this.rowBase,
        left = this.margin + unit;
      ctx.fillText(track.Title, left, base - this.rowGap);
      ctx.fillText(`By ${track.User}`, left, base);
      if (preview?.loading) {
        const textRight =
          left +
          Math.max(ctx.measureText(track.Title).width, ctx.measureText(`By ${track.User}`).width);
        App.AnimationsLayer.DrawSprite(
          ctx,
          'loading',
          textRight + 14 * unit,
          base - this.rowGap * 0.5 - 4 * unit,
          6,
          true,
        );
      }
      const chevronY = base - 8 * unit,
        chevronX = this.margin + this.pageW - 20 * unit;
      App.StrokeColor(ctx, txt);
      ctx.beginPath();
      ctx.moveTo(chevronX - 5 * unit, chevronY - 2.5 * unit);
      ctx.lineTo(chevronX, chevronY + 2.5 * unit);
      ctx.lineTo(chevronX + 5 * unit, chevronY - 2.5 * unit);
      ctx.stroke();
    }
    if (this.loadingMore)
      App.AnimationsLayer.DrawSprite(
        ctx,
        'loading',
        half,
        this.rowTop(results.length) + this.rowH * 0.5,
        16,
        true,
      );
    ctx.restore();
    if (results.length) return;
    App.FillColor(ctx, txt);
    const middle = (this.listTop + this.listBottom) * 0.5;
    if (block?.Searching) App.AnimationsLayer.DrawSprite(ctx, 'loading', half, middle, 16, true);
    else {
      ctx.font = App.Metrics.TxtHeader;
      ctx.textAlign = 'center';
      ctx.fillText(this.copy.noResults.toUpperCase(), half, middle + 10 * unit);
    }
  }
}
