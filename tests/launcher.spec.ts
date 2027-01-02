import { expect, test } from "@playwright/test";

for (const scenario of ["ready", "fresh", "progress"]) {
  test(`${scenario} fits all five checks in the launcher window`, async ({ page }) => {
    await page.goto(`/?scenario=${scenario}`);
    if (scenario === "progress") {
      await expect(page.getByTestId("card-teamspeak").getByRole("progressbar")).toBeVisible();
    }
    await page.evaluate(() => document.fonts.ready);
    for (const id of ["gta", "fivem", "teamspeak", "voice_plugin", "discord"]) {
      await expect(page.getByTestId(`card-${id}`)).toBeInViewport({ ratio: 1 });
    }
    await expect(page.getByTestId("play")).toBeInViewport({ ratio: 1 });
  });
}

test("private details are masked until hovered or focused and remain easy to copy", async ({ page }) => {
  await page.goto("/?scenario=ready");
  const name = page.getByText("Mara Lindner", { exact: true });
  const path = page.getByText(/SteamLibrary/);
  const id = page.getByTestId("teamspeak-id");
  const value = id.getByText(/^A+=$/);
  await expect(id).toBeVisible();
  await expect(name).toBeHidden();
  await expect(path).toBeHidden();
  await expect(value).toBeHidden();
  await id.hover();
  await expect(value).toBeVisible();
  await page.getByTestId("teamspeak-id-copy").click();
  await expect(value).toBeHidden();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(await value.textContent());
  await page.getByTestId("detail-discord").locator("[data-concealed]").hover();
  await expect(name).toBeVisible();
  await page.mouse.move(0, 0);
  await expect(name).toBeHidden();
  await page.getByTestId("link-help").focus();
  await page.keyboard.press("Tab");
  await expect(page.getByTestId("detail-gta")).toBeFocused();
  await expect(path).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(path).toBeHidden();
});

for (const [scenario, hint] of [
  ["fivem-restart-required", "Beende FiveM über das Spielmenü"],
  ["fivem-settings-failed", "FiveM.app\\CitizenFX.ini"],
] as const) {
  test(`${scenario} allows retrying or cancelling but never bypassing the check`, async ({ page }) => {
    await page.goto(`/?scenario=${scenario}`);
    const play = page.getByTestId("play");
    const dialog = page.getByRole("dialog");
    const retry = dialog.getByRole("button", { name: "Erneut prüfen" });
    await play.click();
    await expect(dialog).toContainText(hint);
    await expect(dialog.getByTestId("attention-ignore")).toHaveCount(0);
    await retry.click();
    await expect(play).toBeDisabled();
    await expect(retry).toBeEnabled();
    await expect(dialog).toContainText(hint);
    await dialog.getByRole("button", { name: "Abbrechen" }).click();
    await expect(dialog).toHaveCount(0);
    await expect(play).toBeEnabled();
  });
}

test("the first failed connection has its own message and can be dismissed", async ({ page }) => {
  await page.goto("/?scenario=join-failed");
  await expect(page.getByTestId("session-text")).toContainText("Anmeldung");
  await expect(page.getByRole("button", { name: "Erneut verbinden" })).toHaveCount(0);
  await page.getByTestId("session-dismiss").click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByTestId("play")).toBeEnabled();
});

for (const [scenario, hint] of [
  ["server-info-failed", "Serverdaten nicht laden"],
  ["server-starting", "GVMP-Server startet"],
] as const) {
  test(`${scenario} lets the player copy a report and try again`, async ({ page }) => {
    await page.goto(`/?scenario=${scenario}`);
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText(hint);
    await expect(dialog.getByTestId("copy-diagnostics")).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(dialog.getByTestId("copy-diagnostics")).toHaveText("Diagnose kopiert");
    const report = await page.evaluate(() => navigator.clipboard.readText());
    expect(report).toContain(`session=${scenario.replaceAll("-", "_")}`);
    expect(report).not.toMatch(/Mara|AAAAAAA|Spieler|SteamLibrary|\\|OnConnectionError/);
    await page.keyboard.press("Tab");
    await expect(dialog.getByTestId("session-dismiss")).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(dialog.getByRole("button", { name: "Erneut verbinden" })).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(dialog).toHaveCount(0);
    await expect(page.getByTestId("play")).toBeDisabled();
    await expect(page.getByTestId("play-note")).toContainText("FiveM startet");
  });
}

test("Escape dismisses a failed join but leaves a pending rejoin alone", async ({ page }) => {
  await page.goto("/?scenario=server-starting");
  await expect(page.getByTestId("session-failed")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByTestId("play")).toBeEnabled();

  await page.goto("/?scenario=rejoin");
  const cancel = page.getByTestId("session-cancel");
  await expect(cancel).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(cancel).toBeVisible();
  await cancel.click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
});

test("a failed Discord restart keeps the dialog open instead of sending a second game link", async ({ page }) => {
  await page.goto("/?scenario=discord-close-failed");
  await page.getByTestId("discord-help-restart").click();
  await expect(page.getByRole("alert")).toContainText("Schließe FiveM selbst");
  await expect(page.getByTestId("discord-help-restart")).toBeEnabled();
});

test("the previous beta stays playable and can be upgraded to the stable plugin", async ({ page }) => {
  await page.goto("/?scenario=voice-update");
  const card = page.getByTestId("card-voice_plugin");
  await expect(card).toContainText("Version 1.2.6-beta-8");
  await expect(page.getByTestId("play")).toBeEnabled();
  await page.getByRole("button", { name: "Aktualisieren" }).click();
  await expect(page.getByTestId("play")).toBeDisabled();
  await expect(card).toContainText("Version 1.3.0", { timeout: 10000 });
  await expect(card.getByRole("button", { name: "Aktualisieren" })).toHaveCount(0);
  await expect(page.getByTestId("play")).toBeEnabled();
});

test("unknown plugins are left in place until the user chooses to reinstall", async ({ page }) => {
  await page.goto("/?scenario=voice-unknown");
  await expect(page.getByTestId("card-voice_plugin")).toContainText("Version unbekannt");
  await expect(page.getByRole("button", { name: "Neu installieren" })).toBeVisible();
  await expect(page.getByTestId("play")).toBeEnabled();
});

test("a failed update check allows playing without suggesting a missing release", async ({ page }) => {
  await page.goto("/?scenario=check-failed");
  await expect(page.getByTestId("update-banner")).toContainText("Update-Prüfung");
  await expect(page.getByTestId("update-download")).toHaveCount(0);
  await expect(page.getByTestId("play")).toBeEnabled();
});

test("a failed download or signature check keeps play available without a manual download", async ({ page }) => {
  await page.goto("/?scenario=download-failed");
  await expect(page.getByTestId("update-banner")).toContainText("Signaturprüfung");
  await expect(page.getByTestId("update-download")).toHaveCount(0);
  await expect(page.getByTestId("play")).toBeEnabled();
});

test("a verified update that cannot be installed offers the manual download", async ({ page }) => {
  await page.goto("/?scenario=update-failed");
  await expect(page.getByTestId("update-download")).toBeVisible();
  await expect(page.getByTestId("play")).toBeEnabled();
});

test("a running launcher update blocks starting the game", async ({ page }) => {
  await page.goto("/?scenario=update");
  await expect(page.getByTestId("update-banner")).toBeVisible();
  await expect(page.getByTestId("play")).toBeDisabled();
});

test("new profiles opt in to rejoining and can copy a privacy-friendly support report", async ({ page }) => {
  await page.goto("/?scenario=ready");
  await expect(page.getByTestId("detail-discord")).toContainText("Mara");
  await page.getByTestId("settings").click();
  await expect(page.getByRole("button", { name: "Schließen", exact: true }).last()).toBeInViewport({ ratio: 1 });
  await expect(page.getByTestId("auto-rejoin")).not.toBeChecked();
  await page.getByTestId("auto-rejoin").click();
  await expect(page.getByTestId("auto-rejoin")).toBeChecked();
  await page.getByTestId("copy-diagnostics").click();
  await expect(page.getByTestId("copy-diagnostics")).toHaveText("Diagnose kopiert");
  const text = await page.evaluate(() => navigator.clipboard.readText());
  expect(text).toContain("auto_rejoin=true");
  expect(text).toContain("voice_plugin ready");
  expect(text).not.toMatch(/Mara|AAAAAAA|Spieler|SteamLibrary|\\/);
});
