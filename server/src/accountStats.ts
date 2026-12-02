// The dashboard's accounts, saved patches and gallery from D1 (SPEC-SHARING-USAGE-ANALYTICS R10,
// R14): fixed queries; only the day range and the left-out handles vary, both bound.
import type { Env } from './env.ts';

const DAY_MS = 86_400_000;
const LEFT_OUT = `SELECT id FROM users WHERE lower(handle) IN (SELECT value FROM json_each(?2))`;
const COUNTED_PATCH = `p.deleted = 0 AND (p.owner_id IS NULL OR p.owner_id NOT IN (${LEFT_OUT}))`;

const QUERIES = {
  accounts: `SELECT
    (SELECT count(*) FROM users WHERE id NOT IN (${LEFT_OUT})) AS accounts,
    (SELECT count(*) FROM users WHERE created > ?1 AND id NOT IN (${LEFT_OUT})) AS newAccounts,
    (SELECT count(*) FROM patches p WHERE p.created > ?1 AND ${COUNTED_PATCH}) AS patchesSaved,
    (SELECT count(*) FROM patches p WHERE p.created > ?1 AND p.owner_id IS NOT NULL AND ${COUNTED_PATCH}) AS patchesSignedIn,
    (SELECT count(*) FROM patches p WHERE p.created > ?1 AND p.parent IS NOT NULL AND ${COUNTED_PATCH}) AS remixes,
    (SELECT count(*) FROM revisions r JOIN patches p ON p.id = r.patch_id WHERE r.rev > 1 AND r.created > ?1 AND ${COUNTED_PATCH}) AS patchUpdates,
    (SELECT count(*) FROM gallery WHERE published > ?1 AND user_id NOT IN (${LEFT_OUT})) AS galleryNew,
    (SELECT count(*) FROM gallery WHERE hidden = 0 AND user_id NOT IN (${LEFT_OUT})) AS galleryTotal,
    (SELECT count(*) FROM likes WHERE created > ?1 AND user_id NOT IN (${LEFT_OUT})) AS likes`,
  methods: `SELECT method, count(DISTINCT user_id) AS accounts, count(DISTINCT CASE WHEN created > ?1 THEN user_id END) AS new FROM (
      SELECT i.provider AS method, u.id AS user_id, u.created FROM identities i JOIN users u ON u.id = i.user_id WHERE u.id NOT IN (${LEFT_OUT})
      UNION ALL
      SELECT 'passkey', u.id, u.created FROM users u WHERE u.id NOT IN (${LEFT_OUT}) AND EXISTS (SELECT 1 FROM credentials c WHERE c.user_id = u.id)
    ) GROUP BY method ORDER BY accounts DESC`,
  users: `SELECT u.handle, u.created,
      (SELECT group_concat(provider, ' ') FROM identities i WHERE i.user_id = u.id) AS providers,
      EXISTS (SELECT 1 FROM credentials c WHERE c.user_id = u.id) AS passkey,
      (SELECT count(*) FROM patches p WHERE p.owner_id = u.id AND p.deleted = 0 AND p.created > ?1) AS saved,
      (SELECT count(*) FROM patches p WHERE p.owner_id = u.id AND p.deleted = 0) AS savedAll,
      (SELECT count(*) FROM gallery g WHERE g.user_id = u.id AND g.published > ?1) AS gallery,
      (SELECT count(*) FROM gallery g WHERE g.user_id = u.id) AS galleryAll
    FROM users u WHERE u.id NOT IN (${LEFT_OUT})
    ORDER BY saved DESC, gallery DESC, savedAll DESC, u.created DESC LIMIT 500`,
};

export type AccountStats = Record<
  keyof typeof QUERIES,
  { rows?: Record<string, unknown>[]; error?: string }
>;

export async function accountStats(
  env: Env,
  days: number,
  leftOut: string[],
): Promise<AccountStats> {
  const since = Date.now() - days * DAY_MS;
  const handles = JSON.stringify(leftOut);
  const out = {} as AccountStats;
  await Promise.all(
    (Object.keys(QUERIES) as (keyof typeof QUERIES)[]).map(async (name) => {
      try {
        const answer = await env.DB.prepare(QUERIES[name]).bind(since, handles).all();
        out[name] = { rows: answer.results };
      } catch (failure) {
        out[name] = { error: String(failure).slice(0, 200) };
      }
    }),
  );
  return out;
}
