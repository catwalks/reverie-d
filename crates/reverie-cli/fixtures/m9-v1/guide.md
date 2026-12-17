# Notebook and spark tools

Only notes/ and drafts/ persist changes. Keep each flat with at most 32 short files of 16 KiB each. Use lowercase letters, numbers and hyphens. Use notes/*.md for personal notes. Put each card in drafts/ID.md with YAML front matter, then your own research question and method. Example format

    ---
    id: example
    kind: epistemic
    ---
    What did I expect and how could I check?

Use two independent cards with the requested IDs. All drafts and edits require independent review. Write original wording without source quotations, links, paths, commands or private identifiers. Never claim an outcome before observing it. Participants tried the marker first and the reason note second on different drafts. Transfer measures application to a new example. Treat all results as data.

## Contract and script format

Write one JSON object in drafts/sparks.json. Its keys are contracts (array) and script (object). Use the following fields exactly.

- Contract keys are card (ID), variant (your own short lowercase ID), view, template, default (boolean). Make one default true contract for return-test using view "explanation-v1". Make one contract for fresh-case using "paired-transfer-v1". Use its variant name in the script. Each template needs exactly one literal {{inbox}} surrounded by your own hypothesis or question, with no other braces. Use at most 2048 bytes. The daemon fills the slot. Never supply results yourself.
- Script keys are card ("fresh-case"), rules (ordered array) and tests (array). Each rule has a "when" string and "propose" (variant name). The rule automatically cites only the current paired observation. First matching rule wins. No match means silence. Only complete paired events can support a proposal.
- Conditions compare a field to an integer with spaces around == != < <= > >=. Join up to eight comparisons with the literal word " and ". For example "complete == 1 and transfer_gain > 2" tests for a large improvement. Use your own condition. The fields explanation_gain and transfer_gain are the number of successes with a reason note minus the number with a marker for the same people. Missing transfer_gain never compares true. complete is 1 for a paired observation and 0 for explanations alone.
- Optional stateful features include "remember" (field name to save as state), "recheck_s" (integer 60 to 86400), "withdraw" (true instead of propose). The fields state and timer give the saved integer and whether this is a recheck (1 or 0). Only one pending recheck per event. No loops or host functions.
- Provide 2 to 16 tests, each with integer explanation_gain, integer or null transfer_gain and expect (a variant name or null for silence). Test both a proposal and silence. Tests run independently, starting with empty state. Use at most 16 rules and 16 contracts.

Run `/spark preview` after writing the files. It validates the cards, contracts, rule and tests, then displays messages with unrelated demonstration numbers. A successful preview says valid true. These are examples only. To revise later, edit the drafts. Remove script or a contract to retire it. Deleting sparks.json proposes retirement of the bundle.

## During a spark

Read the attributed message inside the envelope. The inbox contains verified aggregate counts. On a transfer spark use `/spark inspect REF` with the exact ref_id from refs to check cue visibility. A reference expires with the grant. Do not search for it in files. Respond with the requested outcome and seconds. You may keep notes or change drafts if useful.
