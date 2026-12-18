// About's links into the guide: a row in v1's about type and Connect's link type, left-aligned
// and centred between the tabs' line and v1's about text, which moves down to make room.
import { pageWidth } from '../../accountPage/metrics.ts';
import { App, Dimensions } from '../../shim.ts';
import { GUIDE } from '../about.ts';
import { ABOUT_TAB, type SettingsContext, tabPageTop } from './context.ts';
import type { AppSettingsPanel, PanelPoint } from './settingsView.ts';

/** How far v1's about text moves down for a one-line row, in units. */
const ABOUT_DROP = 30,
  PHONE_ABOUT_DROP = 70;
/** Between the label and the links, and between links (Connect's spacer), in units. */
const LABEL_GAP = 24,
  LINK_GAP = 24,
  PHONE_LINK_GAP = 18;
/** The links' second line when they don't fit beside the label, in units. */
const WRAP_LINE = 26;

interface GuideRow {
  labelY: number;
  links: { x: number; y: number; w: number }[];
  gap: number;
}

const shown = (panel: AppSettingsPanel) =>
  !App.NoLinks &&
  (panel.MenuItems.at(ABOUT_TAB)?.YOffset ?? -panel.DrawTo.Height) > -panel.DrawTo.Height;

const capHeight = (ctx: CanvasRenderingContext2D) => {
  ctx.font = App.Metrics.TxtLarge;
  return ctx.measureText('B').actualBoundingBoxAscent;
};

/** The row's links laid out from `left` with the label's baseline at `y`; wrapped when the links
 * don't fit beside the label. */
function layout(panel: AppSettingsPanel, y: number): GuideRow & { wrapped: boolean } {
  const ctx = panel.Ctx,
    unit = App.Unit,
    width = pageWidth(),
    left = App.Width * 0.5 - width * 0.5;
  ctx.font = App.Metrics.TxtLarge;
  const labelWidth = ctx.measureText(GUIDE.label).width;
  ctx.font = App.Metrics.TxtMid;
  const widths = GUIDE.links.map((link) => ctx.measureText(link.label.toUpperCase()).width),
    gap = (App.SettingsPhone ? PHONE_LINK_GAP : LINK_GAP) * unit,
    linksWidth = widths.reduce((a, b) => a + b, 0) + gap * (widths.length - 1);
  let x = left + labelWidth + LABEL_GAP * unit,
    linkY = y;
  const wrapped = x + linksWidth > left + width;
  if (wrapped) {
    x = left;
    linkY += WRAP_LINE * unit;
  }
  const links = widths.map((linkWidth) => {
    const link = { x, y: linkY, w: linkWidth };
    x += linkWidth + gap;
    return link;
  });
  return { labelY: y, links, gap, wrapped };
}

/** How far v1's about text and people move down for the row, in px (0: no row). */
export function guideDrop(panel: AppSettingsPanel): number {
  if (App.NoLinks) return 0;
  const unit = App.Unit,
    drop = (App.SettingsPhone ? PHONE_ABOUT_DROP : ABOUT_DROP) * unit;
  return layout(panel, 0).wrapped ? drop + WRAP_LINE * unit : drop;
}

/** Run v1's About drawing or hit tests with its page moved down for the row. */
export function withGuideDrop<T>(panel: AppSettingsPanel, run: () => T, withoutAbout = false): T {
  const item = panel.MenuItems.at(ABOUT_TAB),
    drop = guideDrop(panel);
  if (!item || !drop) return run();
  const offset = item.YOffset,
    about = panel._Attribution.about;
  item.YOffset = offset + drop;
  if (withoutAbout) panel._Attribution.about = '';
  try {
    return run();
  } finally {
    item.YOffset = offset;
    panel._Attribution.about = about;
  }
}

/** The row as it rests: the same space above it (from the tabs' line) as below it (to the
 * about text's capitals). */
function guideRow(panel: AppSettingsPanel): GuideRow | null {
  if (!shown(panel)) return null;
  const unit = App.Unit,
    page = tabPageTop(panel, ABOUT_TAB, unit),
    line = page - 60 * unit,
    cap = capHeight(panel.Ctx),
    probe = layout(panel, 0),
    height = cap + (probe.wrapped ? WRAP_LINE * unit : 0),
    aboutCapTop = page + guideDrop(panel) - cap;
  return layout(panel, line + (aboutCapTop - line - height) / 2 + cap);
}

export function installAboutGuide(context: SettingsContext): void {
  const panel = context.panel;
  panel.guideLinks = () => {
    const row = guideRow(panel),
      pixelRatio = App.Metrics.PixelRatio;
    return row
      ? row.links.map((link, i) => ({
          label: GUIDE.links[i].label.toUpperCase(),
          url: GUIDE.links[i].url,
          x: (link.x + link.w / 2) / pixelRatio,
          y: (link.y - 5 * App.Unit) / pixelRatio,
          w: link.w / pixelRatio,
        }))
      : null;
  };
}

export function hitAboutGuide(context: SettingsContext, point: PanelPoint): void {
  const panel = context.panel,
    row = panel._OpenTab === ABOUT_TAB ? guideRow(panel) : null,
    unit = App.Unit;
  context.hover.guide = row
    ? row.links.findIndex((link) =>
        Dimensions.hitRect(
          link.x - row.gap / 2,
          link.y - 20 * unit,
          link.w + row.gap,
          30 * unit,
          point.x,
          point.y,
        ),
      )
    : -1;
}

/** A press on a guide link; true when it took the press. */
export function pressAboutGuide(context: SettingsContext): boolean {
  if (context.hover.guide < 0) return false;
  window.open(GUIDE.links[context.hover.guide].url, '_blank');
  return true;
}

/** v1's about text where the row moved it, then the label, the links with Connect's dividers,
 * and v1's hover underline. */
export function drawAboutGuide(context: SettingsContext): void {
  const panel = context.panel,
    row = guideRow(panel);
  if (!row) return;
  const ctx = panel.Ctx,
    unit = App.Unit,
    width = pageWidth(),
    left = App.Width * 0.5 - width * 0.5,
    aboutY = tabPageTop(panel, ABOUT_TAB, unit) + guideDrop(panel),
    textColour = App.Palette[App.ThemeManager.Txt];
  App.FillColor(ctx, textColour);
  ctx.font = App.Metrics.TxtLarge;
  ctx.textAlign = 'left';
  context.v1Panel.WordWrap(
    ctx,
    panel._Attribution.about,
    left,
    aboutY,
    16 * unit,
    Math.ceil(width),
  );
  ctx.font = App.Metrics.TxtLarge;
  ctx.fillText(GUIDE.label, left, row.labelY);
  ctx.font = App.Metrics.TxtMid;
  ctx.lineWidth = 1;
  row.links.forEach((link, i) => {
    App.FillColor(ctx, textColour);
    ctx.fillText(GUIDE.links[i].label.toUpperCase(), link.x, link.y);
    const next = row.links.at(i + 1);
    App.StrokeColor(ctx, App.Palette[1]);
    if (next?.y === link.y) {
      const x = link.x + link.w + row.gap / 2;
      ctx.beginPath();
      ctx.moveTo(x, link.y - 15 * unit);
      ctx.lineTo(x, link.y + 10 * unit);
      ctx.stroke();
    }
    if (context.hover.guide === i) {
      App.StrokeColor(ctx, textColour);
      ctx.beginPath();
      ctx.moveTo(link.x, link.y + 2 * unit);
      ctx.lineTo(link.x + link.w, link.y + 2 * unit);
      ctx.stroke();
    }
  });
}
