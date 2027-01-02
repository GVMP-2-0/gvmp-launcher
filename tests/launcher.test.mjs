import assert from "node:assert/strict";
import { test } from "node:test";

import { connectionFailure, diagnosticText, isUpdating } from "../src/lib/launcher.ts";

test("displays failed joins including exhausted retries even without a previous reconnect", () => {
  for (const outcome of [
    "server_starting", "server_info_failed",
    "still_rejected", "other_error", "start_failed", "timed_out", "close_blocked", "server_unreachable", "gave_up",
  ]) {
    assert.ok(connectionFailure(outcome), outcome);
  }
});

test("keeps normal exits and the separate Discord dialog out of generic connection errors", () => {
  for (const outcome of ["connected", "stopped", "game_closed", "kicked", "discord_missing"]) {
    assert.equal(connectionFailure(outcome), null, outcome);
  }
});

test("an unavailable feed or a failed update releases the play button", () => {
  assert.equal(isUpdating(null), false);
  for (const phase of ["check_failed", "download_failed", "failed"]) assert.equal(isUpdating({ phase }), false);
  for (const phase of ["available", "downloading", "installing"]) assert.equal(isUpdating({ phase }), true);
});

test("support text only includes status codes and version information", () => {
  const privatePath = "C:\\Users\\Example\\Games";
  const report = diagnosticText({
    version: "0.1.0",
    launcher: {
      components: [
        { id: "gta", status: "ready", detail: privatePath },
        {
          id: "voice_plugin", status: "ready", reason: "voice_update_available",
          voice_version: { installed: "1.2.6-beta-8", target: "1.3.0" },
        },
      ],
    },
    settings: { close_on_play: false, auto_rejoin: true, gta_path: privatePath },
    identity: { discord: { name: "Example" }, teamspeak: { uid: "private" } },
    failures: { voice_plugin: { code: "installer_failed", detail: privatePath } },
    update: { phase: "check_failed" },
    outcome: "other_error",
  });
  assert.equal(report, [
    "GVMP Launcher 0.1.0",
    "close_on_play=false auto_rejoin=true",
    "update=check_failed session=other_error",
    "gta ready",
    "voice_plugin ready voice_update_available installed=1.2.6-beta-8 target=1.3.0 error=installer_failed",
  ].join("\n"));
});
