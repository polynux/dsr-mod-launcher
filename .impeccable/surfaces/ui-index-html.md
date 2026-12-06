---
version: 1
slug: "ui-index-html"
primary_target: "ui/index.html"
related_targets: []
---

Scope: Bonfire launcher window (ui/index.html), Operate mode. Two views: Play (everyday) and Setup (rare).
Audience/job: the author, right before playing DSR on Linux: see readiness and active mods, maybe toggle or install a mod, launch.
Constraints: offline (bundled fonts), CSP self-only, 900x640 minimum window, keep Bonfire name and flame icon.

## Direction contract

THESIS: The launcher is a hearth. Readiness is heat: the Launch area is cold ash when something blocks the game, smoulders when there are warnings, burns ember-orange when ready, and flares while the game runs. Refuses the category default of a grey sidebar launcher with a blue Play button, and the old gold-on-black card stack.

OWN-WORLD: Warm ash greys from soot (#171513) to pale ash text (#e8e1d6), one ember orange (#e2763a) reserved for the lit state and the primary action, amber and a dull red only for warnings and errors. Alegreya Sans for all UI at one body size, Alegreya bold for the wordmark only, monospace only for paths and commands. Flat ash panels separated by tone, no gold, no gradients on text, no uppercase tracked labels.

STORY: Open, glance at the hearth (lit or not, and the one next fix if not), check which mods are kindled, press Launch or Ctrl+Enter. Setup is one tab away and explains each field once.

FIRST VIEWPORT: Top bar with flame mark, wordmark, Play/Setup tabs, save state on the right. Play view: left column (about 380px) is the hearth: flame mark above a state line, a one-line summary of runtime, Mod Engine, mods, gamescope, the Launch button, then checklist and last-launch row. Right column fills the rest with the mod list (install and refresh actions in its header) and DLL mods below.

FORM: Ash and Ember, candidate 1 of my grounded list (chosen by the user as Impeccable's pick over the rolled Memorial Brass). Seed key bc824a9b. Signature move: the hearth's heat (a --heat custom property driving the ember glow under the flame and the Launch button) tracks launch readiness and the running game; one slow breathing motion when lit, static under reduced motion.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
