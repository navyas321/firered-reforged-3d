# Report relay: files the game's problem reports as issues (free Cloudflare Worker; tests: `node --test`; pictures are at most 400 KB and kept 30 days)

Done once, in this folder:

1. `npx wrangler login`
2. `npx wrangler kv namespace create REPORTS`, then put the printed id into `wrangler.toml`.
3. Make the key: https://github.com/settings/personal-access-tokens/new?name=firered-report-relay&description=Files+the+game%27s+problem+reports&expires_in=366&issues=write (choose "Only select repositories": firered-reforged-3d).
   The key ends after a year: before then, make a new one with the same link and repeat step 6.
4. `gh label create from-the-game --repo navyas321/firered-reforged-3d`
5. `npx wrangler deploy` (note the printed `https://...workers.dev` address)
6. `npx wrangler secret put GITHUB_TOKEN`, and paste the key when asked.
7. Write that address as the one line of `relay/address.txt` on the `main` branch. To turn reports off again, write `off` there.

To delete one bad picture (the name is the end of its address, after `/p/`): `npx wrangler kv key delete "pic:<name>" --binding REPORTS --remote`
