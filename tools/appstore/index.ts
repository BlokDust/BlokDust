import { loadPackage } from './package.ts';
import { plan, readDraft } from './draft.ts';
import { upload } from './upload.ts';

async function run([command, ...args]: string[]) {
  if (command === 'status' && !args.length) {
    const draft = await readDraft();
    return {
      version: draft.versionString,
      library: draft.media.map((media) => ({
        file: media.attributes.fileName,
        state: media.attributes.state,
      })),
      placements: draft.groups.map((group) => ({
        kind: group.kind,
        states: group.rows.map((row) => row.attributes.state),
      })),
    };
  }
  if (
    command === 'import'
      ? !args[0] ||
        args[0] === '--check' ||
        (args.length !== 1 && !(args.length === 2 && args[1] === '--check'))
      : command === 'upload'
        ? args.length !== 2 || args[0] !== '--confirm'
        : !['validate', 'diff'].includes(command) || args.length
  )
    throw Error(
      'Expected import <directory> [--check], validate, status, diff or upload --confirm <digest>',
    );
  const { assets, digest } = loadPackage(
    command === 'import' ? args[0] : undefined,
    args[1] === '--check',
  );
  if (command === 'import' || command === 'validate')
    return { digest, files: assets.map((a) => a.file) };
  const draft = await readDraft();
  if (command === 'diff') return plan(draft, assets);
  await upload(draft, assets, args[1]);
  const after = plan(await readDraft(), assets);
  if (
    after.blockers.length ||
    after.info.length ||
    after.copy.length ||
    after.groups.some((group) =>
      group.items.some((item, i) => !item.placement || item.placement !== group.existing[i]?.id),
    )
  )
    throw Error('Draft verification incomplete. Check status and diff.');
  return after;
}
try {
  console.log(JSON.stringify(await run(process.argv.slice(2)), null, 2));
} catch (error) {
  console.error(error instanceof Error ? error.message : 'App Store operation failed');
  process.exitCode = 1;
}
