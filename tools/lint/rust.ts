// Rust checks: rustfmt, and clippy with every warning an error.
import { spawnSync } from 'node:child_process';
import { filesMatching, type FileSelection } from './files.ts';
import { outcomeOf, type CheckOutcome, type LintCheck } from './check.ts';

const RUST_SOURCE = /^engine\/.*(\.rs|Cargo\.(toml|lock))$/;

function cargo(selection: FileSelection, args: string[]): CheckOutcome {
  if (filesMatching(selection, RUST_SOURCE).length === 0) return 'skip';
  console.error(`$ cargo ${args.join(' ')}`);
  const result = spawnSync('cargo', args, { cwd: 'engine', stdio: ['ignore', 2, 2] });
  if (result.error) console.error('cargo is missing: install Rust from https://rustup.rs');
  return outcomeOf(result.status === 0);
}

export const rustfmt: LintCheck = {
  name: 'rustfmt',
  run: (selection, { fix }) => cargo(selection, ['fmt', '--all', ...(fix ? [] : ['--check'])]),
};

export const clippy: LintCheck = {
  name: 'clippy',
  run: (selection) =>
    cargo(selection, [
      'clippy',
      '--quiet',
      '--locked',
      '--workspace',
      '--all-targets',
      '--',
      '--deny',
      'warnings',
    ]),
};
