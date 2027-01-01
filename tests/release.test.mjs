import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { needsUpload, createManifest, releaseForTag, uploadRelease, verifyCdn } from "../scripts/release.mjs";

const expected = {
  channel: "beta",
  version: "1.1.0-beta.1",
  url: "https://cdn.gvmp.de/s/live/launcher/beta/1.1.0-beta.1/GVMP-Launcher.exe",
  manifest: "https://cdn.gvmp.de/s/live/launcher/beta/latest.json",
};

function fixture(tag = "v1.1.0-beta.1") {
  return {
    file: Buffer.from([0x4d, 0x5a, 0, 0x80, 0xff]),
    signature: Buffer.from("c2lnbmF0dXJl\r\n"),
    manifest: Buffer.from(JSON.stringify(createManifest(tag, "c2lnbmF0dXJl\r\n"))),
  };
}

test("the manifest uses the numeric version, the versioned CDN binary and the detached signature", () => {
  const manifest = createManifest("v12.34.56", "  c2lnbmF0dXJl\n");
  assert.equal(manifest.version, "12.34.56");
  assert.deepEqual(manifest.platforms, {
    "windows-x86_64": {
      signature: "c2lnbmF0dXJl",
      url: "https://cdn.gvmp.de/s/live/launcher/stable/12.34.56/GVMP-Launcher.exe",
    },
  });
  assert.equal(releaseForTag("v12.34.56").upload, "https://api.gvmp.de/launcher/release/stable/12.34.56");
  assert.throws(() => createManifest("v1.1.0-beta.1", "  "));
  for (const tag of [
    "", "1.0.0", "v01.1.0", "v0.1", "v1.0.0/extra", "v1.1.0-beta.1?key=value", "v1.0.0-rc.1",
    "v1.0.0+build", "v1.0.0-beta.0", "v1.0.0-beta.01", "v1.0.0-beta", "v1.0.0-beta.1.2",
    "v18446744073709551616.0.0", "v1.0.0\n", undefined,
  ]) {
    assert.throws(() => releaseForTag(tag));
  }
});

test("the beta endpoint receives exactly three multipart files with their original bytes", async () => {
  const files = fixture();
  const result = await uploadRelease("v1.1.0-beta.1", files, "test-only", async (url, init) => {
    const request = new Request(url, init);
    assert.equal(request.url, "https://api.gvmp.de/launcher/release/beta/1.1.0-beta.1");
    assert.equal(request.method, "POST");
    assert.equal(request.redirect, "error");
    assert.equal(request.headers.get("gvmp-key"), "test-only");
    assert.match(request.headers.get("content-type"), /^multipart\/form-data; boundary=/);
    const parts = await request.formData();
    assert.deepEqual([...parts.keys()], ["file", "signature", "manifest"]);
    for (const [field, name] of Object.entries({
      file: "GVMP-Launcher.exe", signature: "GVMP-Launcher.exe.sig", manifest: "latest.json",
    })) {
      const part = parts.get(field);
      assert.equal(part.name, name);
      assert.deepEqual(Buffer.from(await part.arrayBuffer()), files[field]);
    }
    return Response.json(expected);
  });
  assert.deepEqual(result, expected);
});

test("invalid inputs never start an upload", async () => {
  let requests = 0;
  const send = async () => { requests++; return Response.json(expected); };
  await assert.rejects(uploadRelease("v1.1.0-beta.1", fixture(), "", send), /GVMP_API_KEY/);
  await assert.rejects(uploadRelease("v1.1.0-beta.2", fixture(), "test-only", send), /do not match/);
  for (const override of [
    { file: Buffer.alloc(0) },
    { signature: Buffer.from("other") },
    { manifest: Buffer.from(fixture().manifest.toString().replace("/live/", "/")) },
    { manifest: Buffer.from(fixture().manifest.toString().replace("/beta/", "/stable/")) },
  ]) {
    await assert.rejects(uploadRelease("v1.1.0-beta.1", { ...fixture(), ...override }, "test-only", send), /do not match/);
  }
  assert.equal(requests, 0);
});

test("the uploader fails on HTTP errors or an inconsistent response without logging response data", async () => {
  for (const status of [301, 401, 409, 500]) {
    const send = async () => new Response("sensitive response", { status });
    await assert.rejects(uploadRelease("v1.1.0-beta.1", fixture(), "test-only", send), {
      message: `GVMP upload failed (HTTP ${status})`,
    });
  }
  for (const key of Object.keys(expected)) {
    const send = async () => Response.json({ ...expected, [key]: "different" });
    await assert.rejects(uploadRelease("v1.1.0-beta.1", fixture(), "test-only", send), /Unexpected GVMP response/);
  }
  await assert.rejects(uploadRelease("v1.1.0-beta.1", fixture(), "test-only", async () => new Response("invalid")), /Unexpected GVMP response/);
});

test("stable uploads require the stable release path and matching API response", async () => {
  const stable = {
    channel: "stable",
    version: "1.0.0",
    url: "https://cdn.gvmp.de/s/live/launcher/stable/1.0.0/GVMP-Launcher.exe",
    manifest: "https://cdn.gvmp.de/s/live/launcher/stable/latest.json",
  };
  const files = fixture("v1.0.0");
  const result = await uploadRelease("v1.0.0", files, "test-only", async (url, init) => {
    assert.equal(url, "https://api.gvmp.de/launcher/release/stable/1.0.0");
    assert.equal(init.method, "POST");
    return Response.json(stable);
  });
  assert.deepEqual(result, stable);
  const wrongChannel = async () => Response.json({ ...stable, channel: "beta" });
  await assert.rejects(uploadRelease("v1.0.0", files, "test-only", wrongChannel), /Unexpected GVMP response/);
});

test("CDN verification checks the normal feed, signature, URL and the exact executable", async () => {
  for (const tag of ["v1.0.0", "v1.1.0-beta.1"]) {
    const files = fixture(tag);
    const release = releaseForTag(tag);
    const requests = [];
    const send = async (url, init) => {
      requests.push(url);
      assert.equal(init.redirect, "error");
      assert.equal(init.headers["gvmp-key"], undefined);
      return new Response(url === release.manifest ? files.manifest : files.file);
    };
    await verifyCdn(tag, files, send);
    assert.deepEqual(requests, [release.manifest, release.url]);
    await assert.rejects(verifyCdn(tag, { ...files, file: Buffer.from("different") }, send), /executable/);
    await assert.rejects(verifyCdn(tag, { ...files, signature: Buffer.from("different") }, send), /do not match/);
    await assert.rejects(verifyCdn(tag, files, async () => new Response(null, { status: 404 })), /404/);
    assert.equal(await needsUpload(tag, files, (url) => new Response(url === release.url ? files.file : files.manifest)), false);
    const badDate = { ...JSON.parse(files.manifest), pub_date: "invalid" };
    await assert.rejects(verifyCdn(tag, files, async () => Response.json(badDate)), /manifest/);
    await assert.rejects(needsUpload(tag, files, async () => Response.json(badDate)), /manifest/);
    const changed = createManifest(tag, files.signature.toString());
    changed.platforms["windows-x86_64"].url = "https://example.com/other.exe";
    await assert.rejects(verifyCdn(tag, files, async () => Response.json(changed)), /do not match/);
  }
});

test("the first stable upload, previous team build and numeric beta ordering are supported", async () => {
  const live = (version) => async () => Response.json({ version });
  assert.equal(await needsUpload("v1.0.0", fixture("v1.0.0"), async () => new Response(null, { status: 404 })), true);
  assert.equal(await needsUpload("v1.1.0-beta.1", fixture("v1.1.0-beta.1"), live("0.1.7")), true);
  assert.equal(await needsUpload("v1.1.0-beta.10", fixture("v1.1.0-beta.10"), live("1.1.0-beta.9")), true);
  assert.equal(await needsUpload("v1.10.0", fixture("v1.10.0"), live("1.9.9")), true);
  await assert.rejects(needsUpload("v1.0.0", fixture("v1.0.0"), live("1.0.0")), /do not match/);
  await assert.rejects(needsUpload("v1.1.0-beta.1", fixture("v1.1.0-beta.1"), live("1.1.0-beta.2")), /downgrade/);
  await assert.rejects(needsUpload("v1.1.0", fixture("v1.1.0"), live("1.1.0-beta.1")), /channel/);
  await assert.rejects(needsUpload("v1.0.0", fixture("v1.0.0"), async () => new Response(null, { status: 500 })), /500/);
});

test("preparation keeps version files and endpoints in sync without changing voice or server settings", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "gvmp-release-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const folder of ["scripts", "src-tauri"]) mkdirSync(join(dir, folder));
  for (const file of [
    "scripts/prepare-release.mjs", "scripts/check-version.mjs", "scripts/release.mjs", "package.json",
    "package-lock.json", "Cargo.toml", "Cargo.lock", "src-tauri/tauri.conf.json", "launcher.config.json",
  ]) {
    copyFileSync(new URL(`../${file}`, import.meta.url), join(dir, file));
  }
  const run = (script, arg) => execFileSync(process.execPath, [`scripts/${script}.mjs`, arg], {
    cwd: dir, stdio: "pipe", env: { ...process.env, GITHUB_OUTPUT: join(dir, "outputs") },
  });
  const readConfig = () => JSON.parse(readFileSync(join(dir, "launcher.config.json"), "utf8"));
  const original = readConfig();
  for (const [channel, version] of [["beta", "1.1.0-beta.1"], ["stable", "1.1.0"]]) {
    run("prepare-release", version);
    run("check-version", `v${version}`);
    const config = readConfig();
    assert.equal(config.links.download, `https://cdn.gvmp.de/s/live/launcher/${channel}/{version}/GVMP-Launcher.exe`);
    assert.deepEqual(config.voicePlugin, original.voicePlugin);
    assert.deepEqual(config.server, original.server);
    assert.throws(() => run("check-version", "v1.2.0"));
  }
  assert.equal(readFileSync(join(dir, "outputs"), "utf8"), "channel=beta\nchannel=stable\n");
  assert.throws(() => run("prepare-release", "1.2.0-rc.1"));
  const config = readConfig();
  config.links.download = config.links.download.replace("/stable/", "/beta/");
  writeFileSync(join(dir, "launcher.config.json"), JSON.stringify(config));
  assert.throws(() => run("check-version", "v1.1.0"));
});
