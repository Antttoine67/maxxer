# Digest: Prior art, public AI coding-usage leaderboards (r1-1)

Decision served: is a competitive public leaderboard of personal AI coding-tool usage, fed by a local CLI, already done? How do existing ones handle cheating and privacy?
Accessed: 2026-12-06 for all sources. Tool budget: about 16 calls.

**Bottom line:** Yes, it already exists, and several projects compete in it. The leader is tokscale (about 6.0k GitHub stars, 60+ clients, GitHub auth, CLI submit, Wrapped). viberank has the most developed anti-cheat design and says openly that local logs can be forged. Every project has the same weakness: submissions are self-reported local logs. Cheating has happened on tokscale (fabricated #1 entries, "token spoofers"), and the fixes so far are plausibility checks plus moderation, not cryptographic proof.

## Findings

Class key: P = primary (project repo, site or issue tracker), S = secondary (listing or aggregator), SS = search-engine snippet only.

| # | Claim | Source URL | Publisher | Pub date | Confidence | Class |
|---|---|---|---|---|---|---|
| 1 | tokscale is a CLI that tracks token use and cost across 60+ AI coding clients (Claude Code, Codex CLI, Cursor, Gemini CLI, OpenCode, Copilot CLI, Amp, and others). It shows about 6.0k stars, 492 forks and 2,514 commits on main. | https://github.com/junhoyeo/tokscale | junhoyeo (GitHub) | repo live; metrics read 2026-12-06 | High | P |
| 2 | tokscale submission works by `tokscale login` (GitHub browser auth, or `--token`), then `tokscale submit` (`--dry-run`, `--client`, `--since`). There is scheduled non-interactive autosubmit, and an API token can be set for CI. Data is stored as per-day totals that "are never allowed to decrease". | https://github.com/junhoyeo/tokscale | junhoyeo | n/a | High | P |
| 3 | tokscale anti-cheat is "Level 1 validation": arithmetic consistency, no negative values, no future dates, required fields, duplicate detection. Pricing comes from LiteLLM, and unknown models do not get invented spend. The README does not describe any cryptographic or provenance proof. | https://github.com/junhoyeo/tokscale | junhoyeo | n/a | High | P |
| 4 | tokscale gamification includes a global leaderboard, public profiles, a 2D/3D contribution graph, GitHub profile embeds and badges, and `tokscale wrapped` (a shareable PNG with totals, top models and clients, streak and heatmap). | https://github.com/junhoyeo/tokscale | junhoyeo | n/a | High | P |
| 5 | Cheating incident on tokscale: issue #803 "fake results being ingested" (opened 2026-07-01). The maintainer declined to remove single accounts by hand and treated it as a systemic problem (#441). Fixes: PR #443 rejects malformed, duplicate, negative or future payloads; PR #445 limits public surfaces to trusted data and adds a review flow. Commit 928e43c "hide suspect accounts from the leaderboard" was merged and the issue closed on 2026-07-29 via PR #980. | https://github.com/junhoyeo/tokscale/issues/803 | GitHub issue | 2026-07-01 to 07-29 | High | P |
| 6 | Cheating incident on tokscale: issue #1442 (about 2026-10-14) says the #1 user's stats are fabricated. The figures cited were $5.29B cost and 24.81T tokens, about $213 per 1M tokens against roughly $0.5–3 for others, and a peak of about 256B tokens in one day. The reporter proposed caps on tokens per day and per second, cost-per-token bounds, rejecting usage dated before the account was created, outlier flags, and a "report user" button. The reporter closed it 2026-10-17 with no visible maintainer comment. | https://github.com/junhoyeo/tokscale/issues/1442 | GitHub issue | 2026-10-14 / 10-17 | High | P |
| 7 | Cheating on tokscale keeps coming back. Other issues: #1351 "ban / remove obvious token spoofers" (closed 2026-10-03), #1473 "Hide token spoofers" (closed 2026-11-04), and #1265, a moderation weighting for "slopModelName" (closed 2026-09-07). | https://github.com/junhoyeo/tokscale/issues?q=is%3Aissue+fake+OR+cheat+OR+spoof+OR+manipulated | GitHub issue search | 2026-09 to 11 | High (titles only; contents not read) | P |
| 8 | viberank (sculptdotfun, MIT) shows about 121 stars, 22 forks and 402 commits. You submit with `npx viberank-cli`, which reads usage via ccusage, verifies you with GitHub and can autosubmit daily. You can also upload `cc.json` on the web while logged in with GitHub, or use a Claude Code plugin or an MCP server. A raw curl POST with an `X-GitHub-User` header is accepted but is "unverified" and goes to the Open board. | https://github.com/sculptdotfun/viberank | sculptdotfun | metrics read 2026-12-06 | High | P |
| 9 | viberank has the most detailed anti-cheat of the projects reviewed. Checks before storage: token math must be one-sided, per-model cost floors and ceilings, a $150k single-day cap, a per-model breakdown required on large days, valid dates, no negatives. Each machine-day is stored once and replaced only by a larger reading from the same machine. Rate limits apply per machine. Admins flag entries, and "Under review means held". There are three boards: Ranked (GitHub-verified, 10 or fewer plan-equivalents a week), Open, and Fleets (above 10 plan-equivalents). The CLI sends per-month file and byte counts of the transcript folder so the server can detect deleted or rewritten history ("drift"). The README admits "Logs on your own machine can be forged" and says the rules make faking "slow, bounded and visible, not impossible." | https://github.com/sculptdotfun/viberank | sculptdotfun | n/a | High | P |
| 10 | viberank privacy: "Only daily totals leave your machine" (tokens, models, tools, API-equivalent cost). It says "No prompts, code or file contents" are sent. Each machine gets an anonymous random ID. API tokens are stored only as SHA-256 hashes. | https://github.com/sculptdotfun/viberank | sculptdotfun | n/a | High | P |
| 11 | viberank gamification: a weekly league (Monday UTC, frozen 12h in), rank movement and the gap to the person above, head-to-head pages (`/vs/a/b`), private leagues, Monday recap share cards, a README rank badge, a `/records` board, and "Wrapped 2026" opening December 10. "Plan-equivalent" is defined as $1,300 a week of API-equivalent usage. | https://github.com/sculptdotfun/viberank | sculptdotfun | n/a | High | P |
| 12 | viberank's issue tracker (55 issues) shows ongoing integrity work. Examples: #210 (open, 2026-12-03), a held submission from heavy parallel-agent use, which is a false-positive risk; #199, where the cost floor rejected honest free-tier models; #183, an outlier auto-check suggestion; #182, a "Report of top rank"; #127, double counting across two machine IDs; #152, an OAuth upload overwriting CLI history; #119, junk usernames from git config. | https://github.com/sculptdotfun/viberank/issues?q=is%3Aissue | GitHub issues | 2026-08 to 12 | High (titles only) | P |
| 13 | clawdboard (clawdboard.ai; repo github.com/morgen-so/clawdboard-oss) is an open-source Claude Code leaderboard by people at Morgen. You run `npx clawdboard` with GitHub sign-in, and it syncs every couple of hours. It ranks spend, tokens, streaks and model mix, and has profiles, badges, team competition and share cards. It claims "No prompts or code ever leave your machine." Product Hunt launch was about 9 months ago (2026) with only 10 points. No validation is described. | https://www.producthunt.com/products/clawdboard | Product Hunt | ~2026-03 (relative) | Medium | S |
| 14 | tokenmaxxing (`@851-labs/tokenmaxxing`, upstream 851-labs/tokenmaxxing; the fork read has 0 stars) is a "social leaderboard" for Claude Code, Codex, OpenCode, Gemini CLI and Copilot CLI. You run `login` (OAuth device approval) and then `sync` (ccusage-based, daily per-model per-agent aggregates, upsert, optional 5-minute background service). No validation or anti-cheat is described. | https://github.com/solizardking/tokenmaxxing | GitHub fork | n/a | Medium | P (fork) |
| 15 | More entrants appear in search but were not read: clog.sh (a Claude Code leaderboard with profile pages), `@liquidmetal-ai/cc-leaderboard` (npm), leaderboarded.com (team and org AI-token leaderboard, waitlist), claude-top, and promptpulse. | https://leaderboarded.com/blog/posts/ai-token-leaderboard/ ; https://socket.dev/npm/package/@liquidmetal-ai/cc-leaderboard ; https://discord-questions.convex.dev/m/1468069946553532528 | various | unknown | Low | SS |
| 16 | Official provider move, Anthropic: Claude Code analytics for Teams and Enterprise reportedly include a leaderboard of the top 10 users by contribution. This is org-internal, not public, and not on Pro. | https://code.claude.com/docs/en/analytics | Anthropic | unknown | Medium (snippet only, page not fetched) | SS |
| 17 | Official provider move, Cursor: a Cursor forum thread points to an official "Year in Code 2025" page on cursor.com that shows a user's yearly stats (a Wrapped-style feature). | https://forum.cursor.com/t/view-your-year-2025-in-cursor/146960 | Cursor community forum | ~2025-12 | Medium (forum mention; cursor.com page not fetched) | S |
| 18 | No official Anthropic "Claude Code Wrapped" was found. Many community Wrapped tools read `~/.claude` locally, including claude-code-wrapped (PyPI), claude-wrapped (PyPI), cc-wrapped (npm), code-wrapped, and "Year in Code" (Product Hunt). | https://pypi.org/project/claude-code-wrapped/ ; https://github.com/levifig/cc-wrapped | PyPI / GitHub | various | Medium | S |
| 19 | Supply-chain risk around this category: search results showed Socket.dev malicious-package banners (Shai-Hulud, Axios) on pages for cc-leaderboard and cc-wrapped. These appear to be site-wide banners, not findings against those packages. Still, an npx-distributed CLI is exposed to this risk. | https://socket.dev/npm/package/@liquidmetal-ai/cc-leaderboard | Socket.dev | unknown | Low | SS |

## Synthesis

- **Already done?** Yes. At least 4 live public leaderboards use a local CLI that sends usage to a server (tokscale, viberank, clawdboard, tokenmaxxing), plus several more unverified ones. tokscale leads on traction and covers many tools. viberank leads on integrity design and competition mechanics: weekly leagues, head-to-head pages, private leagues.
- **Common pattern:** parse local JSONL logs (often via ccusage), aggregate per day, model and client, then upload after GitHub OAuth or a token. All of them say no prompts or code are sent. All of them add share cards, badges or Wrapped.
- **Anti-cheat today:**
  - schema and arithmetic sanity checks
  - cost-per-token bounds and daily caps
  - storing per-day totals that can only rise
  - machine IDs plus rate limits
  - history "drift" detection using transcript corpus size
  - separate verified, open and fleet boards
  - moderation queues and hiding suspect accounts
- **What nobody claims:** provenance from the provider (signed usage from Anthropic or OpenAI) or attestation. viberank says outright that local logs can be forged.
- **Known failure modes, all from issue trackers:**
  - absurd fabricated #1 entries
  - repeated "spoofer" bans
  - false positives on honest heavy users (parallel agents, cheap or free models)
  - double counting across machines
  - overwrites between upload paths

## Leads worth chasing

1. tokscale #441, PR #445 and PR #980: the actual moderation and "trusted data" design. Also the bodies of #1351 and #1473 (how spoofers were detected).
2. viberank README sections on drift classification (#112, #138, where stats-cache.json is used as a second provenance source) and the "plan-equivalent" cap logic. These are the most advanced published anti-cheat.
3. Traction metrics with dates: tokscale star history (star-history.com), npm weekly downloads for tokscale, viberank-cli and clawdboard, and any launch posts on HN or X (none were found this run).
4. Whether OpenAI exposes official Codex usage stats or a usage API that could provide server-side truth. Same question for the Anthropic Admin usage API for individual Pro/Max users. This decides whether provider-attested scores are possible.
5. Fetch code.claude.com/docs/en/analytics and cursor.com "Year in Code" directly to confirm official features.
6. clog.sh, leaderboarded.com, and the upstream 851-labs/tokenmaxxing star count.

## Looked for but not found

- Any leaderboard using cryptographic or provider-signed proof of usage. None found.
- HN or X viral launch posts with dates for tokscale or viberank. Not surfaced; searches were not run because of budget.
- Maintainer explanation for how #1442 was resolved. There was no comment.
- An official Anthropic or OpenAI public personal-usage leaderboard or Wrapped. Not found. Only Anthropic's org-internal Teams/Enterprise analytics leaderboard (snippet) and Cursor's Year in Code 2025 (forum mention).
- Release dates for tokscale, and the date of viberank's last commit. Not shown on the fetched pages.
