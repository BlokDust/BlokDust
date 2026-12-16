// The examples as @blokdust's gallery patches: published once each, then saved over in place so
// their links stay; `pull` copies a patch saved in the app back into the repo.
import { randomBytes } from 'node:crypto';
import { OFFICIAL, blockTypes, newId, officialId, quote, sql, type Target } from '../gallery/d1.ts';
import { type Example, published, readPatch, savePublished, writePatch } from './list.ts';

const KIND = { tutorial: 'tutorial', example: 'example' } as const;

export async function publish(where: Target & { env: string }, list: Example[]) {
  const owner = await officialId(where, true);
  if (!owner) throw new Error(`no @${OFFICIAL} account`);
  const state = published();
  const ids = (state.ids[where.env] ??= {});
  const done: { slug: string; id: string; action: string }[] = [];
  let time = Date.now();
  for (const example of list) {
    const patch = readPatch(example.slug);
    const title = patch.meta?.title ?? example.slug;
    const json = quote(JSON.stringify(patch));
    const known = ids[example.slug];
    const live = known
      ? (
          await sql<{ rev: number }>(
            where,
            `SELECT rev FROM patches WHERE id = ${quote(known)} AND deleted = 0`,
          )
        )[0]
      : undefined;
    time += 1;
    if (known && live) {
      const rev = live.rev + 1;
      await sql(
        where,
        `INSERT INTO revisions (patch_id, rev, json, title, created) VALUES (${quote(known)}, ${rev}, ${json}, ${quote(title)}, ${time});
        UPDATE patches SET rev = ${rev}, title = ${quote(title)}, updated = ${time} WHERE id = ${quote(known)};
        UPDATE gallery SET title = ${quote(title)}, blocks = ${quote(blockTypes(patch))}, kind = ${quote(KIND[example.kind])} WHERE patch_id = ${quote(known)}`,
      );
      done.push({ slug: example.slug, id: known, action: `saved over (rev ${rev})` });
      continue;
    }
    const id = newId();
    // No edit token can match this hash: the patch changes only by @blokdust saving over it.
    const editHash = randomBytes(32).toString('hex');
    await sql(
      where,
      `INSERT INTO patches (id, title, parent, edit_hash, rev, created, updated, owner_id) VALUES (${quote(id)}, ${quote(title)}, NULL, ${quote(editHash)}, 1, ${time}, ${time}, ${quote(owner)});
      INSERT INTO revisions (patch_id, rev, json, title, created) VALUES (${quote(id)}, 1, ${json}, ${quote(title)}, ${time});
      INSERT INTO gallery (patch_id, user_id, title, blocks, published, kind) VALUES (${quote(id)}, ${quote(owner)}, ${quote(title)}, ${quote(blockTypes(patch))}, ${time}, ${quote(KIND[example.kind])})`,
    );
    ids[example.slug] = id;
    savePublished(state);
    done.push({ slug: example.slug, id, action: 'published' });
  }
  savePublished(state);
  return done;
}

export async function pull(where: Target & { env: string }, list: Example[]) {
  const ids = published().ids[where.env] ?? {};
  const done: { slug: string; rev: number }[] = [];
  for (const example of list) {
    const id = ids[example.slug];
    if (!id) throw new Error(`${example.slug} is not published on ${where.env}`);
    const row = (
      await sql<{ json: string; rev: number }>(
        where,
        `SELECT r.json, r.rev FROM patches p JOIN revisions r ON r.patch_id = p.id AND r.rev = p.rev WHERE p.id = ${quote(id)}`,
      )
    ).at(0);
    if (!row) throw new Error(`${example.slug}: ${id} is gone from ${where.env}`);
    writePatch(example.slug, JSON.parse(row.json));
    done.push({ slug: example.slug, rev: row.rev });
  }
  return done;
}
